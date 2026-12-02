use std::ffi::OsString;
use std::path::Path;

#[derive(Clone, Debug, Default)]
pub struct SignOptions {
    pub bundle_id: Option<String>,
    pub bundle_name: Option<String>,
    pub bundle_version: Option<String>,
    pub min_version: Option<String>,
    pub remove_extensions: bool,
    pub remove_watch: bool,
    pub enable_docs: bool,
    pub force: bool,
}

pub fn sign_args(
    engine: &Path,
    input: &Path,
    output: &Path,
    p12: Option<&Path>,
    password: Option<&str>,
    provision: Option<&Path>,
    options: &SignOptions,
) -> Vec<OsString> {
    let mut args: Vec<OsString> = vec![engine.as_os_str().into()];
    match p12 {
        Some(path) => {
            args.push("-k".into());
            args.push(path.as_os_str().into());
            if let Some(password) = password {
                args.push("-p".into());
                args.push(password.into());
            }
        }
        None => args.push("-a".into()),
    }
    if let Some(path) = provision {
        args.push("-m".into());
        args.push(path.as_os_str().into());
    }
    if let Some(value) = &options.bundle_id {
        args.push("-b".into());
        args.push(value.as_str().into());
    }
    if let Some(value) = &options.bundle_name {
        args.push("-n".into());
        args.push(value.as_str().into());
    }
    if let Some(value) = &options.bundle_version {
        args.push("-r".into());
        args.push(value.as_str().into());
    }
    if let Some(value) = &options.min_version {
        args.push("-M".into());
        args.push(value.as_str().into());
    }
    if options.remove_extensions {
        args.push("-E".into());
    }
    if options.remove_watch {
        args.push("-W".into());
    }
    if options.enable_docs {
        args.push("-S".into());
    }
    if options.force {
        args.push("-f".into());
    }
    args.push("-o".into());
    args.push(output.as_os_str().into());
    args.push(input.as_os_str().into());
    args
}

pub fn check_args(engine: &Path, target: &Path, password: Option<&str>) -> Vec<OsString> {
    let mut args: Vec<OsString> = vec![
        engine.as_os_str().into(),
        "-C".into(),
        target.as_os_str().into(),
    ];
    if let Some(password) = password {
        args.push("-p".into());
        args.push(password.into());
    }
    args
}

pub fn metadata_args(engine: &Path, ipa: &Path, output_dir: &Path) -> Vec<OsString> {
    vec![
        engine.as_os_str().into(),
        "-a".into(),
        "-x".into(),
        output_dir.as_os_str().into(),
        "-o".into(),
        output_dir.join("metadata-out.ipa").as_os_str().into(),
        ipa.as_os_str().into(),
    ]
}

/// Human-readable argv for diagnostics. Never log the returned value unless
/// every secret has been redacted first.
pub fn redacted(args: &[OsString], secret: Option<&str>) -> String {
    args.iter()
        .map(|arg| {
            let text = arg.to_string_lossy();
            if secret.is_some() && text == secret.unwrap_or("") {
                "***".to_string()
            } else {
                text.into_owned()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn phase_for_line(line: &str) -> Option<&'static str> {
    let lower = line.to_ascii_lowercase();
    if lower.contains("unzip") || lower.contains("extract") {
        Some("unzip")
    } else if lower.contains("sign") || lower.contains("codesign") || lower.contains("signature") {
        Some("sign")
    } else if lower.contains("zip") || lower.contains("pack") || lower.contains("archive") {
        Some("zip")
    } else if lower.contains("check") || lower.contains("verify") || lower.contains("done") {
        Some("verify")
    } else {
        None
    }
}

pub fn parse_check_output(text: &str) -> std::collections::HashMap<String, String> {
    let mut fields = std::collections::HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix(">>>") else {
            continue;
        };
        let rest = rest.trim();
        if let Some((key, value)) = rest.split_once(':') {
            fields.insert(key.trim().to_ascii_lowercase(), value.trim().to_string());
        }
    }
    fields
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ad_hoc_has_no_certificate_flags() {
        let args = sign_args(
            Path::new("zsign"),
            Path::new("in.ipa"),
            Path::new("out.ipa"),
            None,
            None,
            None,
            &SignOptions::default(),
        );
        let joined = args
            .iter()
            .map(|a| a.to_string_lossy())
            .collect::<Vec<_>>()
            .join(" ");
        assert!(joined.contains("-a"));
        assert!(!joined.contains("-k"));
    }

    #[test]
    fn password_is_redacted() {
        let args = vec![
            OsString::from("zsign"),
            OsString::from("-p"),
            OsString::from("s3cret"),
        ];
        assert_eq!(redacted(&args, Some("s3cret")), "zsign -p ***");
    }
}
