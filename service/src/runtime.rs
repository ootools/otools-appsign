use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static COUNTER: AtomicU64 = AtomicU64::new(0);

pub fn new_id(prefix: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let counter = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}-{nanos}-{counter:x}")
}

pub fn validate_init(token: &str, origin: &str) -> bool {
    if token.len() != 64 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
        return false;
    }
    if origin.is_empty() || origin.len() > 2048 {
        return false;
    }
    if origin == "otools-plugin://localhost" {
        return true;
    }
    let Ok(url) = url::Url::parse(origin) else {
        return false;
    };
    if !matches!(url.scheme(), "http" | "https" | "tauri") {
        return false;
    }
    if url.host_str().is_none() || !url.username().is_empty() || url.password().is_some() {
        return false;
    }
    if url.query().is_some() || url.fragment().is_some() {
        return false;
    }
    matches!(url.path(), "" | "/")
}

pub fn platform_suffix() -> &'static str {
    if cfg!(target_os = "macos") {
        if cfg!(target_arch = "aarch64") { "macos" } else { "macos-intel" }
    } else if cfg!(target_os = "windows") {
        if cfg!(target_arch = "aarch64") { "windows-arm" } else { "windows" }
    } else if cfg!(target_arch = "aarch64") {
        "linux-arm"
    } else {
        "linux"
    }
}

pub fn data_dir() -> Result<PathBuf, &'static str> {
    if let Some(value) = std::env::var_os("OTOOLS_APPSIGN_DATA") {
        let path = PathBuf::from(value);
        if !path.is_absolute() {
            return Err("invalid data directory");
        }
        std::fs::create_dir_all(&path).map_err(|_| "data directory unavailable")?;
        return Ok(path);
    }
    #[cfg(target_os = "windows")]
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("APPDATA"))
        .map(PathBuf::from);
    #[cfg(not(target_os = "windows"))]
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")));
    let base = base.ok_or("data directory unavailable")?;
    let dir = base.join("otools-appsign");
    std::fs::create_dir_all(&dir).map_err(|_| "data directory unavailable")?;
    Ok(dir)
}

pub fn zsign_path() -> Result<PathBuf, &'static str> {
    if let Some(value) = std::env::var_os("ZSIGN_PATH") {
        let path = PathBuf::from(value);
        if !path.is_absolute() || !path.is_file() {
            return Err("signing engine unavailable");
        }
        return Ok(path);
    }
    let executable = std::env::current_exe().map_err(|_| "runtime location unavailable")?;
    let root = executable
        .parent()
        .and_then(|bin| bin.parent())
        .ok_or("runtime location unavailable")?;
    let name = if cfg!(target_os = "windows") { "zsign.exe" } else { "zsign" };
    let path = root
        .join("resources")
        .join("zsign")
        .join(platform_suffix())
        .join(name);
    if !path.is_file() {
        return Err("signing engine unavailable");
    }
    prepare_bundled_tool(&path)?;
    Ok(path)
}

/// The host archive extractor creates resources as 0644. Repair only the
/// package-owned signing tool; never chmod a developer-supplied path or symlink.
pub fn prepare_bundled_tool(path: &Path) -> Result<(), &'static str> {
    let metadata = std::fs::symlink_metadata(path).map_err(|_| "signing engine unavailable")?;
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err("bundled signing engine must be a regular file");
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = metadata.permissions().mode();
        if mode & 0o100 == 0 {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode | 0o100))
                .map_err(|_| "bundled signing engine permissions unavailable")?;
        }
    }
    Ok(())
}

pub fn safe_input_path(value: &str, allowed: &[&str]) -> Result<PathBuf, &'static str> {
    if value.is_empty() || value.contains('\0') || value.len() > 4096 {
        return Err("invalid path");
    }
    let path = PathBuf::from(value);
    if !path.is_absolute() {
        return Err("path must be absolute");
    }
    let metadata = std::fs::symlink_metadata(&path).map_err(|_| "file not found")?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err("invalid file");
    }
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !allowed.iter().any(|item| *item == extension) {
        return Err("unsupported file type");
    }
    path.canonicalize().map_err(|_| "file not found")
}

pub fn safe_output_path(value: &str) -> Result<PathBuf, &'static str> {
    if value.is_empty() || value.contains('\0') || value.len() > 4096 {
        return Err("invalid output path");
    }
    let path = PathBuf::from(value);
    if !path.is_absolute() {
        return Err("output path must be absolute");
    }
    if path.extension().and_then(|v| v.to_str()).unwrap_or("").to_ascii_lowercase() != "ipa" {
        return Err("output must be an .ipa file");
    }
    let parent = path.parent().ok_or("invalid output path")?;
    if !parent.is_dir() {
        return Err("output directory not found");
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_requires_hex_token_and_known_origin() {
        let token = "a".repeat(64);
        assert!(validate_init(&token, "http://127.0.0.1:1234"));
        assert!(validate_init(&token, "otools-plugin://localhost"));
        assert!(!validate_init(&token, "https://example.com/path"));
        assert!(!validate_init("short", "http://127.0.0.1:1234"));
    }

    #[test]
    fn rejects_relative_and_wrong_extension_paths() {
        assert!(safe_input_path("a.ipa", &["ipa"]).is_err());
        assert_eq!(platform_suffix().is_empty(), false);
    }
}
