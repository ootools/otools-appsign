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

pub fn platform_suffix() -> &'static str {
    if cfg!(target_os = "macos") {
        if cfg!(target_arch = "aarch64") {
            "macos"
        } else {
            "macos-intel"
        }
    } else if cfg!(target_os = "windows") {
        if cfg!(target_arch = "aarch64") {
            "windows-arm"
        } else {
            "windows"
        }
    } else if cfg!(target_arch = "aarch64") {
        "linux-arm"
    } else {
        "linux"
    }
}

pub fn legacy_data_dir() -> Result<PathBuf, &'static str> {
    #[cfg(target_os = "windows")]
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("APPDATA"))
        .map(PathBuf::from);
    #[cfg(not(target_os = "windows"))]
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")));
    Ok(base
        .ok_or("data directory unavailable")?
        .join("otools-appsign"))
}

pub fn data_dir(host: Option<&Path>, legacy: Option<&Path>) -> Result<PathBuf, &'static str> {
    let override_path = std::env::var_os("OTOOLS_APPSIGN_DATA").map(PathBuf::from);
    let selected = if let Some(path) = override_path.as_deref() {
        path
    } else if let Some(legacy) = legacy {
        crate::context::choose_data_dir(host, legacy)
    } else {
        host.ok_or("data directory unavailable")?
    };
    if !selected.is_absolute() {
        return Err("invalid data directory");
    }
    std::fs::create_dir_all(selected).map_err(|_| "data directory unavailable")?;
    selected
        .canonicalize()
        .map_err(|_| "data directory unavailable")
}

pub fn zsign_path(root: &Path) -> Result<PathBuf, &'static str> {
    if let Some(value) = std::env::var_os("ZSIGN_PATH") {
        let path = PathBuf::from(value);
        if !path.is_absolute() || !path.is_file() {
            return Err("signing engine unavailable");
        }
        return Ok(path);
    }
    let name = if cfg!(target_os = "windows") {
        "zsign.exe"
    } else {
        "zsign"
    };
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
    if path
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        != "ipa"
    {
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
    fn signing_engine_resolves_from_the_plugin_not_the_host_executable() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("resources/zsign").join(platform_suffix());
        std::fs::create_dir_all(&folder).unwrap();
        let name = if cfg!(target_os = "windows") {
            "zsign.exe"
        } else {
            "zsign"
        };
        let engine = folder.join(name);
        std::fs::write(&engine, b"fixture").unwrap();
        assert_eq!(zsign_path(root.path()).unwrap(), engine);
    }
    #[test]
    fn ids_are_unique_and_output_paths_reject_relative_values() {
        assert_ne!(new_id("test"), new_id("test"));
        assert!(safe_output_path("relative.ipa").is_err());
    }
}
