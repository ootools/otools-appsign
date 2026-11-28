use crate::{certs, process, runtime, zsign};
use axum::response::sse::{Event, Sse};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::sync::{broadcast, Mutex};
use tokio_util::sync::CancellationToken;
use tokio_stream::{wrappers::BroadcastStream, StreamExt};

#[derive(Clone, Debug, Serialize)]
pub struct JobStatus {
    pub state: String,
    pub phase: String,
    pub percent: u8,
    pub message: String,
    pub output: Option<String>,
    pub diagnostics: Vec<String>,
}

#[derive(Clone)]
struct Job {
    status: JobStatus,
    events: broadcast::Sender<String>,
    cancel: CancellationToken,
}

#[derive(Default)]
pub struct JobRegistry {
    jobs: Arc<Mutex<HashMap<String, Job>>>,
}

#[derive(Debug, Deserialize)]
pub struct SignRequest {
    pub ipa_path: String,
    pub output_path: String,
    pub identity_mode: String,
    pub cert_id: Option<String>,
    pub bundle_id: Option<String>,
    pub bundle_name: Option<String>,
    pub bundle_version: Option<String>,
    pub min_version: Option<String>,
    #[serde(default)]
    pub remove_extensions: bool,
    #[serde(default)]
    pub remove_watch: bool,
    #[serde(default)]
    pub enable_docs: bool,
    #[serde(default)]
    pub force: bool,
}

fn e(message: &'static str) -> String {
    message.to_string()
}

impl JobRegistry {
    async fn insert(&self, id: String, job: Job) {
        self.jobs.lock().await.insert(id, job);
    }

    async fn get(&self, id: &str) -> Result<Job, String> {
        if id.is_empty() || id.contains('/') || id.contains('\\') || id.contains("..") {
            return Err(e("invalid job id"));
        }
        self.jobs.lock().await.get(id).cloned().ok_or_else(|| e("job not found"))
    }

    fn emit(&self, id: &str, line: &str) {
        let Ok(mut jobs) = self.jobs.try_lock() else {
            return;
        };
        let Some(job) = jobs.get_mut(id) else {
            return;
        };
        if let Some(phase) = zsign::phase_for_line(line) {
            job.status.phase = phase.to_string();
            job.status.percent = match phase {
                "unzip" => 15,
                "sign" => 55,
                "zip" => 80,
                _ => 95,
            };
        }
        let payload = json!({
            "state": job.status.state,
            "phase": job.status.phase,
            "percent": job.status.percent,
            "line": line,
        })
        .to_string();
        let _ = job.events.send(payload);
    }
    async fn finish(&self, id: &str, state: &str, message: &str, output: Option<PathBuf>, diagnostics: Vec<String>) {
        let mut jobs = self.jobs.lock().await;
        if let Some(job) = jobs.get_mut(id) {
            job.status.state = state.to_string();
            job.status.phase = "done".to_string();
            job.status.percent = 100;
            job.status.message = message.to_string();
            job.status.output = output.map(|path| path.to_string_lossy().into_owned());
            job.status.diagnostics = diagnostics;
            let _ = job.events.send(
                json!({ "state": state, "phase": "done", "percent": 100, "message": message }).to_string(),
            );
        }
    }

    pub async fn status(&self, id: &str) -> Result<JobStatus, String> {
        Ok(self.get(id).await?.status)
    }

    pub fn events(&self, id: &str) -> Result<Sse<impl tokio_stream::Stream<Item = Result<Event, std::convert::Infallible>> + 'static>, String> {
        let job = self.jobs.try_lock().map_err(|_| e("service busy"))?;
        let job = job.get(id).ok_or_else(|| e("job not found"))?;
        let stream = BroadcastStream::new(job.events.subscribe()).filter_map(|item| match item {
            Ok(payload) => Some(Ok(Event::default().data(payload))),
            Err(_) => None,
        });
        Ok(Sse::new(stream).keep_alive(
            axum::response::sse::KeepAlive::new()
                .interval(std::time::Duration::from_secs(15))
                .text("keepalive"),
        ))
    }

    pub async fn cancel(&self, id: &str) -> Result<(), String> {
        let job = self.get(id).await?;
        job.cancel.cancel();
        Ok(())
    }

    pub async fn artifact(&self, id: &str) -> Result<Vec<u8>, String> {
        let status = self.status(id).await?;
        let path = status.output.ok_or_else(|| e("no signed artifact"))?;
        std::fs::read(path).map_err(|_| e("signed artifact unavailable"))
    }

    pub async fn active_count(&self) -> usize {
        self.jobs
            .lock()
            .await
            .values()
            .filter(|job| job.status.state == "running")
            .count()
    }

    pub async fn shutdown(&self) {
        let jobs = self.jobs.lock().await;
        for job in jobs.values() {
            job.cancel.cancel();
        }
    }

    pub async fn start(
        &self,
        engine: Option<&Path>,
        data_dir: &Path,
        request: SignRequest,
    ) -> Result<String, String> {
        let engine = engine.ok_or_else(|| e("signing engine unavailable"))?.to_path_buf();
        let ipa = runtime::safe_input_path(&request.ipa_path, &["ipa"]).map_err(e)?;
        let output = runtime::safe_output_path(&request.output_path).map_err(e)?;
        let certificate = match request.identity_mode.as_str() {
            "adhoc" => None,
            "certificate" => {
                let id = request.cert_id.as_deref().ok_or_else(|| e("certificate is required"))?;
                Some(certs::get(data_dir, id).map_err(|_| e("certificate unavailable"))?)
            }
            _ => return Err(e("unknown signing mode")),
        };
        let id = runtime::new_id("job");
        let (events, _) = broadcast::channel(512);
        let job = Job {
            status: JobStatus {
                state: "running".to_string(),
                phase: "prepare".to_string(),
                percent: 0,
                message: String::new(),
                output: None,
                diagnostics: Vec::new(),
            },
            events: events.clone(),
            cancel: CancellationToken::new(),
        };
        let cancel = job.cancel.clone();
        self.insert(id.clone(), job).await;

        let worker_registry = Arc::new(self.clone());
        let data_dir = data_dir.to_path_buf();
        let job_id = id.clone();
        let options = zsign::SignOptions {
            bundle_id: request.bundle_id,
            bundle_name: request.bundle_name,
            bundle_version: request.bundle_version,
            min_version: request.min_version,
            remove_extensions: request.remove_extensions,
            remove_watch: request.remove_watch,
            enable_docs: request.enable_docs,
            force: request.force,
        };
        let cancel_token = cancel.clone();
        tokio::spawn(async move {
            let cancelled = cancel_token.clone();
            let result = run_job(
                &worker_registry,
                &job_id,
                &engine,
                &data_dir,
                &ipa,
                &output,
                certificate,
                options,
                cancelled,
            )
            .await;
            match result {
                Ok(message) => {
                    worker_registry.finish(&job_id, "done", &message, Some(output), Vec::new()).await;
                }
                Err(message) => {
                    let state = if cancel_token.is_cancelled() { "cancelled" } else { "failed" };
                    worker_registry.finish(&job_id, state, &message, None, Vec::new()).await;
                }
            }
        });
        Ok(id)
    }
}

impl Clone for JobRegistry {
    fn clone(&self) -> Self {
        Self {
            jobs: self.jobs.clone(),
        }
    }
}

fn spawn_reader<R>(reader: R, registry: Arc<JobRegistry>, id: String)
where
    R: AsyncRead + Unpin + Send + 'static,
{
    tokio::spawn(async move {
        let mut lines = BufReader::new(reader).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            registry.emit(&id, &line);
        }
    });
}

#[allow(clippy::too_many_arguments)]
async fn run_job(
    registry: &Arc<JobRegistry>,
    id: &str,
    engine: &Path,
    data_dir: &Path,
    ipa: &Path,
    output: &Path,
    certificate: Option<(certs::CertSummary, PathBuf, Option<PathBuf>, String)>,
    options: zsign::SignOptions,
    cancel: CancellationToken,
) -> Result<String, String> {
    let temp = tempfile::tempdir().map_err(|_| e("cannot create temporary workspace"))?;
    let input = temp.path().join("input.ipa");
    std::fs::copy(ipa, &input).map_err(|_| e("cannot copy IPA"))?;
    let (p12, password, provision) = match &certificate {
        Some((_, source_p12, source_provision, secret)) => {
            let stored = temp.path().join("cert.p12");
            std::fs::copy(source_p12, &stored).map_err(|_| e("cannot copy certificate"))?;
            let stored_provision = if let Some(path) = source_provision {
                let target = temp.path().join("cert.mobileprovision");
                std::fs::copy(path, &target).map_err(|_| e("cannot copy provisioning profile"))?;
                Some(target)
            } else {
                None
            };
            (Some(stored), Some(secret.clone()), stored_provision)
        }
        None => (None, None, None),
    };
    let signed = temp.path().join("signed.ipa");
    let args = zsign::sign_args(
        engine,
        &input,
        &signed,
        p12.as_deref(),
        password.as_deref(),
        provision.as_deref(),
        &options,
    );
    let mut command = process::local_command(engine);
    command
        .args(&args[1..])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let mut child = command.spawn().map_err(|_| e("cannot start signing engine"))?;
    if let Some(stdout) = child.stdout.take() {
        spawn_reader(stdout, registry.clone(), id.to_string());
    }
    if let Some(stderr) = child.stderr.take() {
        spawn_reader(stderr, registry.clone(), id.to_string());
    }
    let child = Arc::new(Mutex::new(Some(child)));
    let wait_child = child.clone();
    let wait_task = tokio::spawn(async move {
        let mut guard = wait_child.lock().await;
        match guard.as_mut() {
            Some(process) => process.wait().await.map(|status| status.success()).unwrap_or(false),
            None => false,
        }
    });
    let kill_child = child.clone();
    let cancel_for_kill = cancel.clone();
    let kill_task = tokio::spawn(async move {
        cancel_for_kill.cancelled().await;
        let mut guard = kill_child.lock().await;
        if let Some(process) = guard.as_mut() {
            let _ = process.start_kill();
        }
    });
    let success = wait_task.await.unwrap_or(false);
    kill_task.abort();
    if cancel.is_cancelled() {
        return Err(e("signing cancelled"));
    }
    if !success || !signed.is_file() {
        return Err(e("signing engine failed"));
    }
    let part = output.with_extension("ipa.part");
    std::fs::copy(&signed, &part).map_err(|_| e("cannot write output"))?;
    if output.exists() {
        std::fs::remove_file(output).map_err(|_| e("cannot replace output"))?;
    }
    std::fs::rename(&part, output).map_err(|_| e("cannot finalize output"))?;
    let _ = data_dir;
    Ok("signing finished".to_string())
}








