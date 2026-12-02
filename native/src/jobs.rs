use crate::{certs, process, runtime, zsign};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::sync::Mutex;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

#[derive(Clone, Debug, Serialize)]
pub struct JobStatus {
    pub state: String,
    pub phase: String,
    pub percent: u8,
    pub message: String,
    pub output: Option<String>,
    pub diagnostics: Vec<String>,
    pub lines: Vec<String>,
}

#[derive(Clone)]
struct Job {
    status: JobStatus,
    cancel: CancellationToken,
}

#[derive(Default)]
pub struct JobRegistry {
    jobs: Arc<Mutex<HashMap<String, Job>>>,
    tasks: TaskTracker,
    admission: Arc<Mutex<()>>,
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
        self.jobs
            .lock()
            .await
            .get(id)
            .cloned()
            .ok_or_else(|| e("job not found"))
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
        if job.status.lines.len() >= 300 {
            job.status.lines.remove(0);
        }
        job.status.lines.push(line.chars().take(2048).collect());
    }

    async fn finish(
        &self,
        id: &str,
        state: &str,
        message: &str,
        output: Option<PathBuf>,
        diagnostics: Vec<String>,
    ) {
        let mut jobs = self.jobs.lock().await;
        if let Some(job) = jobs.get_mut(id) {
            job.status.state = state.to_string();
            job.status.phase = "done".to_string();
            job.status.percent = 100;
            job.status.message = message.to_string();
            job.status.output = output.map(|path| path.to_string_lossy().into_owned());
            job.status.diagnostics = diagnostics;
        }
    }

    pub async fn status(&self, id: &str) -> Result<JobStatus, String> {
        Ok(self.get(id).await?.status)
    }

    pub async fn cancel(&self, id: &str) -> Result<(), String> {
        let job = self.get(id).await?;
        job.cancel.cancel();
        Ok(())
    }

    pub async fn active_count(&self) -> usize {
        self.jobs
            .lock()
            .await
            .values()
            .filter(|job| job.status.state == "running")
            .count()
    }

    pub async fn cancel_all(&self) -> Result<(), String> {
        let _admission = self.admission.lock().await;
        self.tasks.close();
        for job in self.jobs.lock().await.values() {
            job.cancel.cancel();
        }
        let result =
            tokio::time::timeout(std::time::Duration::from_secs(2), self.tasks.wait()).await;
        self.tasks.reopen();
        result.map_err(|_| e("signing tasks are still stopping"))
    }

    pub async fn shutdown(&self) -> Result<(), String> {
        self.cancel_all().await?;
        self.tasks.close();
        Ok(())
    }

    pub async fn start(
        &self,
        engine: Option<&Path>,
        data_dir: &Path,
        request: SignRequest,
    ) -> Result<String, String> {
        let _admission = self.admission.lock().await;
        let engine = engine
            .ok_or_else(|| e("signing engine unavailable"))?
            .to_path_buf();
        let ipa = runtime::safe_input_path(&request.ipa_path, &["ipa"]).map_err(e)?;
        let output = runtime::safe_output_path(&request.output_path).map_err(e)?;
        let certificate = match request.identity_mode.as_str() {
            "adhoc" => None,
            "certificate" => {
                let id = request
                    .cert_id
                    .as_deref()
                    .ok_or_else(|| e("certificate is required"))?;
                Some(certs::get(data_dir, id).map_err(|_| e("certificate unavailable"))?)
            }
            _ => return Err(e("unknown signing mode")),
        };
        let id = runtime::new_id("job");
        let job = Job {
            status: JobStatus {
                state: "running".to_string(),
                phase: "prepare".to_string(),
                percent: 0,
                message: String::new(),
                output: None,
                diagnostics: Vec::new(),
                lines: Vec::new(),
            },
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
        self.tasks.spawn(async move {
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
                    worker_registry
                        .finish(&job_id, "done", &message, Some(output), Vec::new())
                        .await;
                }
                Err(message) => {
                    let state = if cancel_token.is_cancelled() {
                        "cancelled"
                    } else {
                        "failed"
                    };
                    worker_registry
                        .finish(&job_id, state, &message, None, Vec::new())
                        .await;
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
            tasks: self.tasks.clone(),
            admission: self.admission.clone(),
        }
    }
}

fn spawn_reader<R>(reader: R, registry: Arc<JobRegistry>, id: String) -> tokio::task::JoinHandle<()>
where
    R: AsyncRead + Unpin + Send + 'static,
{
    tokio::spawn(async move {
        let mut lines = BufReader::new(reader).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            registry.emit(&id, &line);
        }
    })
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
    let mut child = command
        .spawn()
        .map_err(|_| e("cannot start signing engine"))?;
    let mut readers = Vec::new();
    if let Some(stdout) = child.stdout.take() {
        readers.push(spawn_reader(stdout, registry.clone(), id.to_string()));
    }
    if let Some(stderr) = child.stderr.take() {
        readers.push(spawn_reader(stderr, registry.clone(), id.to_string()));
    }
    let result = process::wait_or_cancel(child, cancel.clone()).await;
    for reader in readers {
        let _ = reader.await;
    }
    let success = result?;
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
