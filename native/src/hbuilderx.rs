//! HBuilderX / uni-app custom-base discovery.
//! Cloud-packed or offline-SDK bases land in `<project>/unpackage/debug/iOS_debug*.ipa`
//! (CLI projects use `dist/debug`). Standard-base copies are reported separately.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize)]
pub struct BaseProject {
    pub project_path: String,
    pub app_id: String,
    pub app_name: String,
    pub ipa_path: String,
    pub ipa_name: String,
    pub kind: String,
    pub modified: String,
    pub size: u64,
}

#[derive(Debug, Deserialize)]
pub struct ScanRequest {
    pub root: String,
}

#[derive(Debug, Deserialize)]
pub struct OneClickRequest {
    pub ipa_path: String,
    pub identity_mode: String,
    pub cert_id: Option<String>,
    #[serde(default)]
    pub output_mode: String,
}

fn e(message: &'static str) -> String {
    message.to_string()
}

pub fn classify(name: &str) -> Option<&'static str> {
    match name {
        "iOS_debug.ipa" => Some("custom"),
        "iOS_debug_sdk.ipa" => Some("sdk"),
        "iOS_debug_vapor.ipa" => Some("vapor"),
        _ if name.starts_with("iOS_debug_") && name.ends_with(".ipa") => Some("standard_copy"),
        _ => None,
    }
}

fn safe_root(value: &str) -> Result<PathBuf, String> {
    if value.is_empty() || value.contains('\0') || value.len() > 4096 {
        return Err(e("invalid directory"));
    }
    let path = PathBuf::from(value);
    if !path.is_absolute() {
        return Err(e("directory must be absolute"));
    }
    let metadata = std::fs::symlink_metadata(&path).map_err(|_| e("directory not found"))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(e("invalid directory"));
    }
    path.canonicalize().map_err(|_| e("directory not found"))
}

fn manifest_info(project: &Path) -> (String, String) {
    let bytes = match std::fs::read(project.join("manifest.json")) {
        Ok(bytes) => bytes,
        Err(_) => return (String::new(), String::new()),
    };
    let value: serde_json::Value = match serde_json::from_slice(&bytes) {
        Ok(value) => value,
        Err(_) => return (String::new(), String::new()),
    };
    let pick = |keys: &[&str]| -> String {
        for key in keys {
            if let Some(text) = value.get(*key).and_then(serde_json::Value::as_str) {
                return text.to_string();
            }
        }
        String::new()
    };
    (pick(&["appid", "appId"]), pick(&["name"]))
}

fn is_debug_dir(dir: &Path) -> bool {
    if dir.file_name().and_then(|v| v.to_str()) != Some("debug") {
        return false;
    }
    matches!(
        dir.parent()
            .and_then(|v| v.file_name())
            .and_then(|v| v.to_str()),
        Some("unpackage" | "dist")
    )
}

fn skip_dir(name: &str) -> bool {
    name.starts_with('.')
        || matches!(
            name,
            "node_modules" | "Library" | "target" | "dist-pack" | "HBuilderX"
        )
}

fn walk(root: &Path, depth: u32, out: &mut Vec<BaseProject>) {
    if depth > 6 || out.len() >= 80 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    let mut dirs = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        let Ok(metadata) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if metadata.file_type().is_symlink() {
            continue;
        }
        if metadata.is_file() && is_debug_dir(root) && name.to_ascii_lowercase().ends_with(".ipa") {
            let Some(kind) = classify(&name) else {
                continue;
            };
            let modified = metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|duration| duration.as_secs().to_string())
                .unwrap_or_default();
            let project = root.parent().and_then(Path::parent).unwrap_or(root);
            let (app_id, app_name) = manifest_info(project);
            out.push(BaseProject {
                project_path: project.to_string_lossy().into_owned(),
                app_id,
                app_name,
                ipa_path: path.to_string_lossy().into_owned(),
                ipa_name: name,
                kind: kind.to_string(),
                modified,
                size: metadata.len(),
            });
            continue;
        }
        if metadata.is_dir() && !skip_dir(&name) {
            dirs.push(path);
        }
    }
    for dir in dirs {
        walk(&dir, depth + 1, out);
    }
}

pub fn scan(root: &str) -> Result<Vec<BaseProject>, String> {
    let root = safe_root(root)?;
    let mut found = Vec::new();
    walk(&root, 0, &mut found);
    found.sort_by(|a, b| b.modified.cmp(&a.modified));
    found.truncate(50);
    Ok(found)
}

pub fn resolve_output(ipa_path: &str, output_mode: &str) -> Result<String, String> {
    let ipa = crate::runtime::safe_input_path(ipa_path, &["ipa"])
        .map_err(|_| e("base package not found"))?;
    let output = match output_mode {
        "inplace" => ipa,
        "beside" | "" => ipa.with_file_name("iOS_debug_signed.ipa"),
        _ => return Err(e("unknown output mode")),
    };
    let text = output.to_string_lossy().into_owned();
    crate::runtime::safe_output_path(&text)
        .map(|path| path.to_string_lossy().into_owned())
        .map_err(|message| message.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_custom_base_only() {
        assert_eq!(classify("iOS_debug.ipa"), Some("custom"));
        assert_eq!(classify("iOS_debug_sdk.ipa"), Some("sdk"));
        assert_eq!(classify("iOS_debug_4.71.ipa"), Some("standard_copy"));
        assert_eq!(classify("Payload.ipa"), None);
    }

    #[test]
    fn output_defaults_to_signed_sibling() {
        let root = std::env::temp_dir().join("appsign-hbuilderx-test");
        std::fs::create_dir_all(&root).ok();
        let ipa = root.join("iOS_debug.ipa");
        std::fs::write(&ipa, b"ipa").ok();
        let result = resolve_output(&ipa.to_string_lossy(), "beside").unwrap();
        assert!(result.ends_with("iOS_debug_signed.ipa"));
        let inplace = resolve_output(&ipa.to_string_lossy(), "inplace").unwrap();
        assert!(inplace.ends_with("iOS_debug.ipa"));
        std::fs::remove_dir_all(root).ok();
    }
}
