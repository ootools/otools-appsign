use otools_appsign_native::NativePlugin;
use serde_json::{json, Value};
use std::path::Path;

fn invoke(
    plugin: &NativePlugin,
    package: &Path,
    data: &Path,
    method: &str,
    payload: Value,
) -> Value {
    plugin
        .invoke(json!({"method":method,"payload":payload,"pluginDir":package,"pluginDataDir":data}))
}

#[test]
fn startup_and_settings_use_native_commands_without_a_server() {
    let package = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let plugin = NativePlugin::new(None);
    let status = invoke(
        &plugin,
        package.path(),
        data.path(),
        "appsign_status",
        json!({}),
    );
    assert_eq!(status["ok"], true, "{status}");
    assert_eq!(status["data"]["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(status["data"]["jobsActive"], 0);
    for (method, key) in [("appsign_certs", "certs"), ("appsign_accounts", "accounts")] {
        let result = invoke(&plugin, package.path(), data.path(), method, json!({}));
        assert_eq!(result["data"][key], json!([]));
    }
    let settings = invoke(
        &plugin,
        package.path(),
        data.path(),
        "appsign_set_settings",
        json!({"anisette_url":"https://example.invalid"}),
    );
    assert_eq!(settings["ok"], true);
    let settings = invoke(
        &plugin,
        package.path(),
        data.path(),
        "appsign_settings",
        json!({}),
    );
    assert_eq!(settings["data"]["anisetteUrl"], "https://example.invalid");
    assert_eq!(
        plugin.invoke(json!({"method":"__otools_shutdown__"}))["ok"],
        true
    );
}

#[test]
fn invalid_commands_and_payloads_return_native_errors() {
    let package = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let plugin = NativePlugin::new(None);
    for (method, payload) in [
        ("not-a-command", json!({})),
        ("appsign_sign", json!({})),
        ("appsign_job", json!({"id":"../outside"})),
        (
            "appsign_add_account",
            json!({"apple_id":"bad","password":"x"}),
        ),
    ] {
        let result = invoke(&plugin, package.path(), data.path(), method, payload);
        assert_eq!(result["ok"], false, "{result}");
        assert!(result["error"]
            .as_str()
            .is_some_and(|text| !text.is_empty()));
    }
}

#[test]
fn closing_a_view_does_not_disable_the_native_plugin() {
    let package = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let plugin = NativePlugin::new(None);
    assert_eq!(
        invoke(
            &plugin,
            package.path(),
            data.path(),
            "appsign_close",
            json!({})
        )["ok"],
        true
    );
    assert_eq!(
        invoke(
            &plugin,
            package.path(),
            data.path(),
            "appsign_status",
            json!({})
        )["ok"],
        true
    );
    assert_eq!(
        plugin.invoke(json!({"method":"__otools_shutdown__"}))["ok"],
        true
    );
}

#[test]
fn a_loaded_library_rejects_context_switching_and_reopens_after_shutdown() {
    let package = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    let plugin = NativePlugin::new(None);
    assert_eq!(
        invoke(
            &plugin,
            package.path(),
            data.path(),
            "appsign_status",
            json!({})
        )["ok"],
        true
    );
    assert_eq!(
        invoke(
            &plugin,
            package.path(),
            other.path(),
            "appsign_status",
            json!({})
        )["ok"],
        false
    );
    assert_eq!(
        plugin.invoke(json!({"method":"__otools_shutdown__"}))["ok"],
        true
    );
    assert_eq!(
        invoke(
            &plugin,
            package.path(),
            other.path(),
            "appsign_status",
            json!({})
        )["ok"],
        true
    );
}
