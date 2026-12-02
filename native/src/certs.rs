use crate::{process, runtime, zsign};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CertSummary {
    pub id: String,
    pub label: String,
    pub subject: String,
    pub cert_type: String,
    pub team_id: String,
    pub expiry: String,
    pub valid: bool,
}

fn e(message: &'static str) -> String {
    message.to_string()
}

fn meta_path(data_dir: &Path, id: &str) -> PathBuf {
    data_dir.join("certs").join(id).join("meta.json")
}

fn secrets_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("secrets")
}

fn store_secret(data_dir: &Path, id: &str, password: &str) -> Result<(), String> {
    if let Ok(entry) = keyring::Entry::new("otools-appsign", id) {
        if entry.set_password(password).is_ok() {
            return Ok(());
        }
    }
    // Headless Linux / unavailable keyring fallback: 0600 file, never logged.
    let dir = secrets_dir(data_dir);
    std::fs::create_dir_all(&dir).map_err(|_| e("cannot create secret store"))?;
    let path = dir.join(id);
    std::fs::write(&path, password).map_err(|_| e("cannot store credential"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

fn load_secret(data_dir: &Path, id: &str) -> Result<String, String> {
    if let Ok(entry) = keyring::Entry::new("otools-appsign", id) {
        if let Ok(password) = entry.get_password() {
            return Ok(password);
        }
    }
    let path = secrets_dir(data_dir).join(id);
    std::fs::read_to_string(&path).map_err(|_| e("credential unavailable"))
}

fn delete_secret(data_dir: &Path, id: &str) {
    if let Ok(entry) = keyring::Entry::new("otools-appsign", id) {
        let _ = entry.delete_credential();
    }
    let _ = std::fs::remove_file(secrets_dir(data_dir).join(id));
}

fn read_meta(data_dir: &Path, id: &str) -> Result<CertSummary, String> {
    let bytes = std::fs::read(meta_path(data_dir, id)).map_err(|_| e("certificate not found"))?;
    serde_json::from_slice(&bytes).map_err(|_| e("certificate metadata damaged"))
}

pub fn list(data_dir: &Path) -> Vec<CertSummary> {
    let mut result = Vec::new();
    let root = data_dir.join("certs");
    let Ok(entries) = std::fs::read_dir(&root) else {
        return result;
    };
    for entry in entries.flatten() {
        let id = entry.file_name().to_string_lossy().into_owned();
        if let Ok(summary) = read_meta(data_dir, &id) {
            result.push(summary);
        }
    }
    result.sort_by(|a, b| b.id.cmp(&a.id));
    result
}

pub fn get(
    data_dir: &Path,
    id: &str,
) -> Result<(CertSummary, PathBuf, Option<PathBuf>, String), String> {
    if id.is_empty() || id.contains('/') || id.contains('\\') || id.contains("..") {
        return Err(e("invalid certificate id"));
    }
    let summary = read_meta(data_dir, id)?;
    let dir = data_dir.join("certs").join(id);
    let p12 = dir.join("cert.p12");
    if !p12.is_file() {
        return Err(e("certificate file missing"));
    }
    let provision = dir.join("cert.mobileprovision");
    let provision = if provision.is_file() {
        Some(provision)
    } else {
        None
    };
    let password = load_secret(data_dir, id)?;
    Ok((summary, p12, provision, password))
}

pub async fn import(
    data_dir: &Path,
    engine: Option<&Path>,
    p12_path: &str,
    password: &str,
    provision_path: Option<&str>,
    label: &str,
) -> Result<CertSummary, String> {
    let p12 = runtime::safe_input_path(p12_path, &["p12", "pfx"]).map_err(e)?;
    let provision = match provision_path {
        Some(value) if !value.trim().is_empty() => {
            Some(runtime::safe_input_path(value, &["mobileprovision"]).map_err(e)?)
        }
        _ => None,
    };
    if password.is_empty() {
        return Err(e("P12 password is required"));
    }
    if label.chars().count() > 120 {
        return Err(e("label is too long"));
    }
    let id = runtime::new_id("cert");
    let dir = data_dir.join("certs").join(&id);
    std::fs::create_dir_all(&dir).map_err(|_| e("cannot create certificate directory"))?;
    let stored_p12 = dir.join("cert.p12");
    std::fs::copy(&p12, &stored_p12).map_err(|_| e("cannot store certificate"))?;
    if let Some(path) = &provision {
        std::fs::copy(path, dir.join("cert.mobileprovision"))
            .map_err(|_| e("cannot store provisioning profile"))?;
    }
    store_secret(data_dir, &id, password)?;

    let mut summary = CertSummary {
        id: id.clone(),
        label: label.trim().to_string(),
        subject: String::new(),
        cert_type: String::new(),
        team_id: String::new(),
        expiry: String::new(),
        valid: true,
    };
    if let Some(engine) = engine {
        let args = zsign::check_args(engine, &stored_p12, Some(password));
        match process::local_command(engine)
            .args(args.iter().skip(1))
            .output()
            .await
        {
            Ok(output) => {
                let text = format!(
                    "{}{}",
                    String::from_utf8_lossy(&output.stdout),
                    String::from_utf8_lossy(&output.stderr)
                );
                let fields = zsign::parse_check_output(&text);
                summary.subject = fields.get("name").cloned().unwrap_or_default();
                summary.cert_type = fields.get("type").cloned().unwrap_or_default();
                summary.team_id = fields.get("team").cloned().unwrap_or_default();
                summary.expiry = fields.get("expires").cloned().unwrap_or_default();
                let ocsp = fields.get("ocsp").map(String::as_str).unwrap_or("");
                summary.valid = !ocsp.to_ascii_lowercase().starts_with("revoked");
            }
            Err(_) => summary.valid = false,
        }
    }
    let bytes = serde_json::to_vec(&summary).map_err(|_| e("cannot serialize certificate"))?;
    std::fs::write(meta_path(data_dir, &id), bytes).map_err(|_| e("cannot save certificate"))?;
    Ok(summary)
}

pub async fn check(
    data_dir: &Path,
    engine: Option<&Path>,
    id: &str,
) -> Result<serde_json::Value, String> {
    let (summary, p12, provision, password) = get(data_dir, id)?;
    let Some(engine) = engine else {
        return Err(e("signing engine unavailable"));
    };
    let target = provision.as_ref().unwrap_or(&p12);
    let args = zsign::check_args(
        engine,
        target,
        if provision.is_none() {
            Some(&password)
        } else {
            None
        },
    );
    let output = process::local_command(engine)
        .args(args.iter().skip(1))
        .output()
        .await
        .map_err(|_| e("cannot run signing engine"))?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let fields = zsign::parse_check_output(&text);
    Ok(serde_json::json!({
        "valid": output.status.success(),
        "summary": summary,
        "details": fields,
    }))
}

pub fn delete(data_dir: &Path, id: &str) -> Result<(), String> {
    if id.is_empty() || id.contains('/') || id.contains('\\') || id.contains("..") {
        return Err(e("invalid certificate id"));
    }
    std::fs::remove_dir_all(data_dir.join("certs").join(id))
        .map_err(|_| e("certificate not found"))?;
    delete_secret(data_dir, id);
    Ok(())
}
