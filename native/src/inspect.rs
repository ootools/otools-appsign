use crate::{process, runtime, zsign};
use serde_json::Value;
use std::path::Path;

fn pick_string(object: &Value, keys: &[&str]) -> String {
    for key in keys {
        if let Some(value) = object.get(*key).and_then(Value::as_str) {
            if !value.is_empty() {
                return value.to_string();
            }
        }
    }
    String::new()
}

pub async fn inspect(engine: &Path, ipa_path: &str) -> Result<Value, String> {
    let ipa = runtime::safe_input_path(ipa_path, &["ipa"]).map_err(|value| value.to_string())?;
    let temp = tempfile::tempdir().map_err(|_| "cannot create temporary directory".to_string())?;
    let args = zsign::metadata_args(engine, &ipa, temp.path());
    let output = process::local_command(engine)
        .args(args.iter().skip(1))
        .output()
        .await
        .map_err(|_| "cannot run signing engine".to_string())?;
    if !output.status.success() {
        return Err("cannot read IPA metadata".to_string());
    }
    let meta_path = temp.path().join("metadata.json");
    let bytes = std::fs::read(&meta_path).map_err(|_| "metadata not found".to_string())?;
    let metadata: Value =
        serde_json::from_slice(&bytes).map_err(|_| "metadata damaged".to_string())?;
    let mut icon = String::new();
    if let Ok(entries) = std::fs::read_dir(temp.path()) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|value| value.to_str()) == Some("png") {
                if let Ok(image) = std::fs::read(&path) {
                    use base64::Engine;
                    let encoded = base64::engine::general_purpose::STANDARD.encode(image);
                    icon = format!("data:image/png;base64,{encoded}");
                    break;
                }
            }
        }
    }
    Ok(serde_json::json!({
        "bundleId": pick_string(&metadata, &["AppBundleIdentifier", "CFBundleIdentifier", "bundleId"]),
        "name": pick_string(&metadata, &["AppName", "CFBundleDisplayName", "CFBundleName"]),
        "version": pick_string(&metadata, &["AppVersion", "CFBundleShortVersionString", "CFBundleVersion"]),
        "minVersion": pick_string(&metadata, &["MinimumOSVersion", "minVersion"]),
        "teamId": pick_string(&metadata, &["teamId", "TeamID"]),
        "iconDataUrl": icon,
    }))
}
