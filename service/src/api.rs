use crate::{accounts, auth::Guard, certs, hbuilderx, inspect, jobs};
use axum::{
    body::Body,
    extract::{Path, State},
    http::{header, HeaderMap, HeaderValue, Method, Request, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::json;
use std::{
    path::{Path as StdPath, PathBuf},
    sync::{Arc, RwLock},
    time::Instant,
};
use tokio_util::sync::CancellationToken;

#[derive(Clone)]
pub struct AppState {
    pub guard: Guard,
    pub origin: String,
    pub zsign: Option<PathBuf>,
    pub data_dir: Arc<PathBuf>,
    pub jobs: Arc<jobs::JobRegistry>,
    pub anisette_url: Arc<RwLock<String>>,
    pub started: Instant,
    pub shutdown: CancellationToken,
}

impl AppState {
    pub fn new(token: String, origin: String, zsign: Option<PathBuf>, data_dir: PathBuf, port: u16) -> Self {
        let anisette = std::env::var("APPSIGN_ANISETTE_URL")
            .unwrap_or_else(|_| "https://new.ani.sidestore.io".to_string());
        Self {
            guard: Guard::new(token, origin.clone(), port),
            origin,
            zsign,
            data_dir: Arc::new(data_dir),
            jobs: Arc::new(jobs::JobRegistry::default()),
            anisette_url: Arc::new(RwLock::new(anisette)),
            started: Instant::now(),
            shutdown: CancellationToken::new(),
        }
    }

    pub async fn shutdown(&self) {
        self.shutdown.cancel();
        self.jobs.shutdown().await;
    }

    fn engine(&self) -> Option<&StdPath> {
        self.zsign.as_deref()
    }
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/api/status", get(status))
        .route("/api/certs", get(list_certs))
        .route("/api/certs/import", post(import_cert))
        .route("/api/certs/{id}/check", post(check_cert))
        .route("/api/certs/{id}", delete(delete_cert))
        .route("/api/accounts", get(list_accounts).post(add_account))
        .route("/api/accounts/{id}", delete(delete_account))
        .route("/api/accounts/{id}/validate", post(validate_account))
        .route("/api/inspect", post(inspect_ipa))
        .route("/api/hbuilderx/scan", post(hbuilderx_scan))
        .route("/api/hbuilderx/one-click", post(hbuilderx_one_click))
        .route("/api/sign", post(start_sign))
        .route("/api/sign/{id}", get(sign_status))
        .route("/api/sign/{id}/events", get(sign_events))
        .route("/api/sign/{id}/cancel", post(cancel_sign))
        .route("/api/artifact/{id}", get(artifact))
        .route("/api/settings", get(get_settings).post(set_settings))
        .route("/api/close", post(close))
        .fallback(not_found)
        .with_state(state.clone())
        .layer(middleware::from_fn_with_state(state, auth_and_cors))
}

fn error(status: StatusCode, message: impl AsRef<str>) -> Response {
    (status, Json(json!({ "error": message.as_ref() }))).into_response()
}

fn add_cors(headers: &mut HeaderMap, origin: &str) {
    if let Ok(value) = HeaderValue::from_str(origin) {
        headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, value);
    }
    headers.insert(header::VARY, HeaderValue::from_static("Origin"));
}

async fn auth_and_cors(
    State(state): State<AppState>,
    request: Request<Body>,
    next: Next,
) -> Response {
    let mut request = request;
    let token_in_query = request
        .uri()
        .query()
        .and_then(|query| query.split('&').find(|pair| pair.starts_with("access_token=")))
        .and_then(|pair| pair.strip_prefix("access_token="))
        .map(|value| value == state.guard.token())
        .unwrap_or(false);
    if request.method() == Method::GET
        && !request.headers().contains_key(header::AUTHORIZATION)
        && token_in_query
    {
        let value = HeaderValue::from_str(&format!("Bearer {}", state.guard.token()))
            .unwrap_or_else(|_| HeaderValue::from_static("Bearer "));
        request.headers_mut().insert(header::AUTHORIZATION, value);
    }
    let method = request.method().clone();
    let headers = request.headers().clone();
    match state.guard.check(&method, &headers) {
        Ok(()) if method == Method::OPTIONS => {
            let mut response = StatusCode::NO_CONTENT.into_response();
            add_cors(response.headers_mut(), &state.origin);
            response
        }
        Ok(()) => {
            let mut response = next.run(request).await;
            add_cors(response.headers_mut(), &state.origin);
            response
                .headers_mut()
                .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            response
                .headers_mut()
                .insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
            response
        }
        Err(status) => error(status, "forbidden"),
    }
}

async fn not_found() -> StatusCode {
    StatusCode::NOT_FOUND
}

async fn status(State(state): State<AppState>) -> Json<serde_json::Value> {
    Json(json!({
        "version": env!("CARGO_PKG_VERSION"),
        "uptimeSeconds": state.started.elapsed().as_secs(),
        "zsignAvailable": state.zsign.is_some(),
        "anisetteConfigured": state.anisette_url.read().map(|v| !v.is_empty()).unwrap_or(false),
        "jobsActive": state.jobs.active_count().await,
        "certCount": certs::list(&state.data_dir).len(),
        "accountCount": accounts::list(&state.data_dir).len(),
    }))
}

async fn get_settings(State(state): State<AppState>) -> Json<serde_json::Value> {
    Json(json!({
        "anisetteUrl": state.anisette_url.read().map(|v| v.clone()).unwrap_or_default(),
        "zsignAvailable": state.zsign.is_some(),
    }))
}

#[derive(Debug, Deserialize)]
struct SettingsRequest {
    anisette_url: String,
}

async fn set_settings(
    State(state): State<AppState>,
    Json(request): Json<SettingsRequest>,
) -> Response {
    if request.anisette_url.len() > 512 {
        return error(StatusCode::BAD_REQUEST, "URL is too long");
    }
    match state.anisette_url.write() {
        Ok(mut url) => *url = request.anisette_url,
        Err(_) => return error(StatusCode::INTERNAL_SERVER_ERROR, "settings unavailable"),
    }
    Json(json!({ "ok": true })).into_response()
}

#[derive(Debug, Deserialize)]
struct ImportCertRequest {
    p12_path: String,
    password: String,
    provision_path: Option<String>,
    label: Option<String>,
}

async fn list_certs(State(state): State<AppState>) -> Json<serde_json::Value> {
    Json(json!({ "certs": certs::list(&state.data_dir) }))
}

async fn import_cert(
    State(state): State<AppState>,
    Json(request): Json<ImportCertRequest>,
) -> Response {
    match certs::import(
        &state.data_dir,
        state.engine(),
        &request.p12_path,
        &request.password,
        request.provision_path.as_deref(),
        request.label.as_deref().unwrap_or(""),
    )
    .await
    {
        Ok(summary) => Json(json!({ "certId": summary.id, "summary": summary, "warnings": [] })).into_response(),
        Err(message) => error(StatusCode::BAD_REQUEST, message),
    }
}

async fn check_cert(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Response {
    match certs::check(&state.data_dir, state.engine(), &id).await {
        Ok(result) => Json(result).into_response(),
        Err(message) => error(StatusCode::BAD_REQUEST, message),
    }
}

async fn delete_cert(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Response {
    match certs::delete(&state.data_dir, &id) {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(message) => error(StatusCode::BAD_REQUEST, message),
    }
}

async fn list_accounts(State(state): State<AppState>) -> Json<serde_json::Value> {
    Json(json!({ "accounts": accounts::list(&state.data_dir) }))
}

#[derive(Debug, Deserialize)]
struct AddAccountRequest {
    apple_id: String,
    password: String,
    label: Option<String>,
}

async fn add_account(
    State(state): State<AppState>,
    Json(request): Json<AddAccountRequest>,
) -> Response {
    match accounts::add(
        &state.data_dir,
        &request.apple_id,
        &request.password,
        request.label.as_deref().unwrap_or(""),
    ) {
        Ok(account) => Json(json!({ "accountId": account.id, "state": account.state })).into_response(),
        Err(message) => error(StatusCode::BAD_REQUEST, message),
    }
}

async fn delete_account(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Response {
    match accounts::delete(&state.data_dir, &id) {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(message) => error(StatusCode::BAD_REQUEST, message),
    }
}

#[derive(Debug, Deserialize)]
struct ValidateRequest {
    code: Option<String>,
}

async fn validate_account(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(request): Json<ValidateRequest>,
) -> Response {
    match accounts::validate(&state.data_dir, &id, request.code.as_deref()) {
        Ok(result) => Json(result).into_response(),
        Err(message) => error(StatusCode::BAD_REQUEST, message),
    }
}

#[derive(Debug, Deserialize)]
struct InspectRequest {
    ipa_path: String,
}

async fn inspect_ipa(
    State(state): State<AppState>,
    Json(request): Json<InspectRequest>,
) -> Response {
    let Some(engine) = state.engine() else {
        return error(StatusCode::SERVICE_UNAVAILABLE, "signing engine unavailable");
    };
    match inspect::inspect(engine, &request.ipa_path).await {
        Ok(result) => Json(result).into_response(),
        Err(message) => error(StatusCode::BAD_REQUEST, message),
    }
}

async fn start_sign(
    State(state): State<AppState>,
    Json(request): Json<jobs::SignRequest>,
) -> Response {
    match state
        .jobs
        .start(state.engine(), &state.data_dir, request)
        .await
    {
        Ok(job_id) => Json(json!({ "jobId": job_id })).into_response(),
        Err(message) => error(StatusCode::BAD_REQUEST, message),
    }
}

async fn sign_status(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Response {
    match state.jobs.status(&id).await {
        Ok(status) => Json(status).into_response(),
        Err(message) => error(StatusCode::NOT_FOUND, message),
    }
}

async fn sign_events(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Response {
    match state.jobs.events(&id) {
        Ok(stream) => stream.into_response(),
        Err(message) => error(StatusCode::NOT_FOUND, message),
    }
}

async fn cancel_sign(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Response {
    match state.jobs.cancel(&id).await {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(message) => error(StatusCode::NOT_FOUND, message),
    }
}

async fn artifact(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Response {
    match state.jobs.artifact(&id).await {
        Ok(bytes) => {
            let mut response = Response::new(Body::from(bytes));
            response.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/octet-stream"),
            );
            response.headers_mut().insert(
                header::CONTENT_DISPOSITION,
                HeaderValue::from_static("attachment; filename=signed.ipa"),
            );
            response
        }
        Err(message) => error(StatusCode::NOT_FOUND, message),
    }
}

async fn hbuilderx_scan(Json(request): Json<hbuilderx::ScanRequest>) -> Response {
    match hbuilderx::scan(&request.root) {
        Ok(projects) => Json(json!({ "projects": projects })).into_response(),
        Err(message) => error(StatusCode::BAD_REQUEST, message),
    }
}

async fn hbuilderx_one_click(
    State(state): State<AppState>,
    Json(request): Json<hbuilderx::OneClickRequest>,
) -> Response {
    let output = match hbuilderx::resolve_output(&request.ipa_path, &request.output_mode) {
        Ok(path) => path,
        Err(message) => return error(StatusCode::BAD_REQUEST, message),
    };
    let sign_request = jobs::SignRequest {
        ipa_path: request.ipa_path.clone(),
        output_path: output.clone(),
        identity_mode: request.identity_mode.clone(),
        cert_id: request.cert_id.clone(),
        bundle_id: None,
        bundle_name: None,
        bundle_version: None,
        min_version: None,
        remove_extensions: false,
        remove_watch: false,
        enable_docs: false,
        force: true,
    };
    match state.jobs.start(state.engine(), &state.data_dir, sign_request).await {
        Ok(job_id) => Json(json!({
            "jobId": job_id,
            "ipaPath": request.ipa_path,
            "outputPath": output,
        })).into_response(),
        Err(message) => error(StatusCode::BAD_REQUEST, message),
    }
}
async fn close(State(state): State<AppState>) -> Response {
    state.shutdown().await;
    Json(json!({ "ok": true })).into_response()
}



