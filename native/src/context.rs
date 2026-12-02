use crate::runtime;
use serde_json::Value;
use std::path::{Path, PathBuf};

pub struct Context {
    pub package: PathBuf,
    pub data: PathBuf,
    requested_data: Option<PathBuf>,
}

fn absolute(value: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(value);
    if value.is_empty() || value.len() > 8192 || !path.is_absolute() {
        return Err("Invalid native plugin directory.".into());
    }
    Ok(path)
}

impl Context {
    pub fn from_request(input: &Value, legacy: Option<&Path>) -> Result<Self, String> {
        let package = absolute(input.get("pluginDir").and_then(Value::as_str).unwrap_or(""))?;
        if !package.is_dir() {
            return Err("Native plugin directory is unavailable.".into());
        }
        let package = package
            .canonicalize()
            .map_err(|_| "Native plugin directory is unavailable.")?;
        let requested_data = input
            .get("pluginDataDir")
            .and_then(Value::as_str)
            .map(absolute)
            .transpose()?;
        let data = runtime::data_dir(requested_data.as_deref(), legacy).map_err(str::to_owned)?;
        Ok(Self {
            package,
            data,
            requested_data,
        })
    }

    pub fn validate_request(&self, input: &Value) -> Result<(), String> {
        let package = absolute(input.get("pluginDir").and_then(Value::as_str).unwrap_or(""))?;
        if package.canonicalize().ok().as_ref() != Some(&self.package) {
            return Err("Native plugin context changed; reload the plugin.".into());
        }
        let data = input
            .get("pluginDataDir")
            .and_then(Value::as_str)
            .map(absolute)
            .transpose()?;
        if data != self.requested_data {
            return Err("Native plugin data directory changed; reload the plugin.".into());
        }
        Ok(())
    }

    pub fn engine(&self) -> Option<PathBuf> {
        runtime::zsign_path(&self.package).ok()
    }
}

pub fn choose_data_dir<'a>(host: Option<&'a Path>, legacy: &'a Path) -> &'a Path {
    if legacy.join("accounts.json").is_file()
        || legacy.join("certs").is_dir()
        || legacy.join("secrets").is_dir()
    {
        legacy
    } else {
        host.unwrap_or(legacy)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn existing_credentials_keep_their_original_directory() {
        let root = tempfile::tempdir().unwrap();
        let host = root.path().join("host");
        let legacy = root.path().join("legacy");
        std::fs::create_dir_all(&legacy).unwrap();
        assert_eq!(choose_data_dir(Some(&host), &legacy), host);
        std::fs::write(legacy.join("accounts.json"), b"[]").unwrap();
        assert_eq!(choose_data_dir(Some(&host), &legacy), legacy);
        assert!(!host.exists());
    }
}
