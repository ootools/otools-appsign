use crate::{accounts, certs, hbuilderx, inspect, jobs};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{path::PathBuf, sync::RwLock, time::Instant};

pub const METHODS: &[&str] = &[
    "appsign_status",
    "appsign_settings",
    "appsign_set_settings",
    "appsign_certs",
    "appsign_import_cert",
    "appsign_check_cert",
    "appsign_delete_cert",
    "appsign_accounts",
    "appsign_add_account",
    "appsign_delete_account",
    "appsign_validate_account",
    "appsign_inspect",
    "appsign_sign",
    "appsign_job",
    "appsign_cancel",
    "appsign_hbuilderx_scan",
    "appsign_hbuilderx_one_click",
    "appsign_close",
];

pub struct Backend {
    pub jobs: jobs::JobRegistry,
    data: PathBuf,
    engine: Option<PathBuf>,
    anisette_url: RwLock<String>,
    started: Instant,
}

fn decode<T: DeserializeOwned>(value: Value) -> Result<T, String> {
    serde_json::from_value(value).map_err(|_| "Invalid native command payload.".into())
}
fn encode(value: impl serde::Serialize) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|_| "Cannot serialize native command result.".into())
}
fn id(payload: &Value) -> Result<&str, String> {
    payload
        .get("id")
        .and_then(Value::as_str)
        .filter(|id| {
            !id.is_empty() && id.len() <= 256 && !id.contains(['/', '\\']) && !id.contains("..")
        })
        .ok_or_else(|| "Invalid record or job ID.".into())
}
#[derive(Deserialize)]
struct SettingsRequest {
    anisette_url: String,
}
#[derive(Deserialize)]
struct ImportCert {
    p12_path: String,
    password: String,
    provision_path: Option<String>,
    label: Option<String>,
}
#[derive(Deserialize)]
struct AddAccount {
    apple_id: String,
    password: String,
    label: Option<String>,
}
#[derive(Deserialize)]
struct Inspect {
    ipa_path: String,
}

impl Backend {
    pub fn new(data: PathBuf, engine: Option<PathBuf>) -> Self {
        Self {
            data,
            engine,
            jobs: jobs::JobRegistry::default(),
            anisette_url: RwLock::new(
                std::env::var("APPSIGN_ANISETTE_URL")
                    .unwrap_or_else(|_| "https://new.ani.sidestore.io".into()),
            ),
            started: Instant::now(),
        }
    }
    pub async fn dispatch(&self, method: &str, payload: Value) -> Result<Value, String> {
        let engine = self.engine.as_deref();
        match method {
            "appsign_status" => Ok(json!({
                "version":env!("CARGO_PKG_VERSION"),"uptimeSeconds":self.started.elapsed().as_secs(),
                "zsignAvailable":engine.is_some(),"anisetteConfigured":self.anisette_url.read().map(|v| !v.is_empty()).unwrap_or(false),
                "jobsActive":self.jobs.active_count().await,"certCount":certs::list(&self.data).len(),"accountCount":accounts::list(&self.data).len()
            })),
            "appsign_settings" => Ok(
                json!({"anisetteUrl":self.anisette_url.read().map(|v| v.clone()).unwrap_or_default(),"zsignAvailable":engine.is_some()}),
            ),
            "appsign_set_settings" => {
                let request: SettingsRequest = decode(payload)?;
                if request.anisette_url.len() > 512 {
                    return Err("URL is too long".into());
                }
                *self
                    .anisette_url
                    .write()
                    .map_err(|_| "Settings unavailable.")? = request.anisette_url;
                Ok(json!({"ok":true}))
            }
            "appsign_certs" => Ok(json!({"certs":certs::list(&self.data)})),
            "appsign_import_cert" => {
                let request: ImportCert = decode(payload)?;
                let summary = certs::import(
                    &self.data,
                    engine,
                    &request.p12_path,
                    &request.password,
                    request.provision_path.as_deref(),
                    request.label.as_deref().unwrap_or(""),
                )
                .await?;
                Ok(json!({"certId":summary.id,"summary":summary,"warnings":[]}))
            }
            "appsign_check_cert" => certs::check(&self.data, engine, id(&payload)?).await,
            "appsign_delete_cert" => {
                certs::delete(&self.data, id(&payload)?)?;
                Ok(json!({"ok":true}))
            }
            "appsign_accounts" => Ok(json!({"accounts":accounts::list(&self.data)})),
            "appsign_add_account" => {
                let request: AddAccount = decode(payload)?;
                let account = accounts::add(
                    &self.data,
                    &request.apple_id,
                    &request.password,
                    request.label.as_deref().unwrap_or(""),
                )?;
                Ok(json!({"accountId":account.id,"state":account.state}))
            }
            "appsign_delete_account" => {
                accounts::delete(&self.data, id(&payload)?)?;
                Ok(json!({"ok":true}))
            }
            "appsign_validate_account" => accounts::validate(
                &self.data,
                id(&payload)?,
                payload.get("code").and_then(Value::as_str),
            ),
            "appsign_inspect" => {
                let request: Inspect = decode(payload)?;
                inspect::inspect(
                    engine.ok_or("Signing engine unavailable.")?,
                    &request.ipa_path,
                )
                .await
            }
            "appsign_sign" => {
                let job_id = self
                    .jobs
                    .start(engine, &self.data, decode(payload)?)
                    .await?;
                Ok(json!({"jobId":job_id}))
            }
            "appsign_job" => encode(self.jobs.status(id(&payload)?).await?),
            "appsign_cancel" => {
                self.jobs.cancel(id(&payload)?).await?;
                Ok(json!({"ok":true}))
            }
            "appsign_hbuilderx_scan" => {
                let request: hbuilderx::ScanRequest = decode(payload)?;
                Ok(json!({"projects":hbuilderx::scan(&request.root)?}))
            }
            "appsign_hbuilderx_one_click" => {
                let request: hbuilderx::OneClickRequest = decode(payload)?;
                let output = hbuilderx::resolve_output(&request.ipa_path, &request.output_mode)?;
                let signing = jobs::SignRequest {
                    ipa_path: request.ipa_path.clone(),
                    output_path: output.clone(),
                    identity_mode: request.identity_mode,
                    cert_id: request.cert_id,
                    bundle_id: None,
                    bundle_name: None,
                    bundle_version: None,
                    min_version: None,
                    remove_extensions: false,
                    remove_watch: false,
                    enable_docs: false,
                    force: true,
                };
                let job_id = self.jobs.start(engine, &self.data, signing).await?;
                Ok(json!({"jobId":job_id,"ipaPath":request.ipa_path,"outputPath":output}))
            }
            "appsign_close" => {
                self.jobs.cancel_all().await?;
                Ok(json!({"ok":true}))
            }
            _ => Err("Unknown method".into()),
        }
    }
}
