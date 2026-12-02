use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AccountSummary {
    pub id: String,
    pub apple_id: String,
    pub label: String,
    pub state: String,
    pub note: String,
}

fn e(message: &'static str) -> String {
    message.to_string()
}

fn accounts_path(data_dir: &Path) -> PathBuf {
    data_dir.join("accounts.json")
}

fn load_all(data_dir: &Path) -> Vec<AccountSummary> {
    let Ok(bytes) = std::fs::read(accounts_path(data_dir)) else {
        return Vec::new();
    };
    serde_json::from_slice(&bytes).unwrap_or_default()
}

fn save_all(data_dir: &Path, accounts: &[AccountSummary]) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(accounts).map_err(|_| e("cannot serialize accounts"))?;
    std::fs::write(accounts_path(data_dir), bytes).map_err(|_| e("cannot save accounts"))
}

fn secret_id(id: &str) -> String {
    format!("account:{id}")
}

fn store_secret(data_dir: &Path, id: &str, password: &str) -> Result<(), String> {
    let key = secret_id(id);
    if let Ok(entry) = keyring::Entry::new("otools-appsign", &key) {
        if entry.set_password(password).is_ok() {
            return Ok(());
        }
    }
    let dir = data_dir.join("secrets");
    std::fs::create_dir_all(&dir).map_err(|_| e("cannot create secret store"))?;
    let path = dir.join(format!("account-{id}"));
    std::fs::write(&path, password).map_err(|_| e("cannot store credential"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

fn load_secret(data_dir: &Path, id: &str) -> Result<String, String> {
    let key = secret_id(id);
    if let Ok(entry) = keyring::Entry::new("otools-appsign", &key) {
        if let Ok(password) = entry.get_password() {
            return Ok(password);
        }
    }
    let path = data_dir.join("secrets").join(format!("account-{id}"));
    std::fs::read_to_string(&path).map_err(|_| e("credential unavailable"))
}

fn delete_secret(data_dir: &Path, id: &str) {
    let key = secret_id(id);
    if let Ok(entry) = keyring::Entry::new("otools-appsign", &key) {
        let _ = entry.delete_credential();
    }
    let _ = std::fs::remove_file(data_dir.join("secrets").join(format!("account-{id}")));
}

fn valid_email(value: &str) -> bool {
    let trimmed = value.trim();
    trimmed.len() >= 6
        && trimmed.len() <= 254
        && !trimmed.starts_with('@')
        && !trimmed.ends_with('@')
        && trimmed.matches('@').count() == 1
        && trimmed
            .split('@')
            .nth(1)
            .is_some_and(|domain| domain.contains('.'))
}

pub fn list(data_dir: &Path) -> Vec<AccountSummary> {
    load_all(data_dir)
}

pub fn add(
    data_dir: &Path,
    apple_id: &str,
    password: &str,
    label: &str,
) -> Result<AccountSummary, String> {
    let apple_id = apple_id.trim();
    if !valid_email(apple_id) {
        return Err(e("Apple ID must be a valid email address"));
    }
    if password.is_empty() {
        return Err(e("password is required"));
    }
    if label.chars().count() > 120 {
        return Err(e("label is too long"));
    }
    let mut accounts = load_all(data_dir);
    if accounts
        .iter()
        .any(|account| account.apple_id.eq_ignore_ascii_case(apple_id))
    {
        return Err(e("account already exists"));
    }
    let account = AccountSummary {
        id: crate::runtime::new_id("account"),
        apple_id: apple_id.to_string(),
        label: label.trim().to_string(),
        state: "unknown".to_string(),
        note: String::new(),
    };
    store_secret(data_dir, &account.id, password)?;
    accounts.push(account.clone());
    save_all(data_dir, &accounts)?;
    Ok(account)
}

pub fn delete(data_dir: &Path, id: &str) -> Result<(), String> {
    if id.is_empty() || id.contains('/') || id.contains('\\') || id.contains("..") {
        return Err(e("invalid account id"));
    }
    let mut accounts = load_all(data_dir);
    let index = accounts
        .iter()
        .position(|account| account.id == id)
        .ok_or_else(|| e("account not found"))?;
    accounts.remove(index);
    save_all(data_dir, &accounts)?;
    delete_secret(data_dir, id);
    Ok(())
}

/// Best-effort validation. v0.1 performs local credential checks only and
/// reports `unsupported` for the live Apple GSA flow; v0.2 will add the
/// isideload-based online path. No credential or token is ever logged.
pub fn validate(
    data_dir: &Path,
    id: &str,
    _code: Option<&str>,
) -> Result<serde_json::Value, String> {
    if id.is_empty() || id.contains('/') || id.contains('\\') || id.contains("..") {
        return Err(e("invalid account id"));
    }
    let account = load_all(data_dir)
        .into_iter()
        .find(|account| account.id == id)
        .ok_or_else(|| e("account not found"))?;
    let credential_ok = load_secret(data_dir, id).is_ok();
    let email_ok = valid_email(&account.apple_id);
    let state = if !email_ok || !credential_ok {
        "invalid_credentials"
    } else {
        "unsupported"
    };
    let detail = if state == "unsupported" {
        "Online Apple validation is not included in v0.1. Local credential checks passed; full validation arrives with v0.2."
    } else {
        "Local credential checks failed."
    };
    Ok(serde_json::json!({
        "state": state,
        "detail": detail,
        "localChecks": { "emailFormat": email_ok, "credentialStored": credential_ok },
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn email_must_be_an_address() {
        assert!(valid_email("dev@example.com"));
        assert!(!valid_email("dev"));
        assert!(!valid_email("@example.com"));
        assert!(!valid_email("dev@example"));
    }
}
