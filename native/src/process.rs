use tokio::process::{Child, Command};

pub fn local_command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut command = Command::new(program);
    command.kill_on_drop(true);
    #[cfg(target_os = "windows")]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

pub async fn terminate(mut child: Child) {
    let _ = child.start_kill();
    if tokio::time::timeout(std::time::Duration::from_millis(800), child.wait())
        .await
        .is_err()
    {
        let _ = child.kill().await;
    }
}

pub async fn wait_or_cancel(
    mut child: Child,
    cancel: tokio_util::sync::CancellationToken,
) -> Result<bool, String> {
    tokio::select! {
        status = child.wait() => Ok(status.map(|status| status.success()).unwrap_or(false)),
        _ = cancel.cancelled() => {
            terminate(child).await;
            Err("signing cancelled".into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "subprocess fixture; launched only by cancellation_reaps_the_child"]
    fn child_waits() {
        std::thread::sleep(std::time::Duration::from_secs(30));
    }
    #[tokio::test]
    async fn cancellation_reaps_the_child() {
        let child = local_command(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "process::tests::child_waits",
                "--ignored",
                "--nocapture",
            ])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let cancel = tokio_util::sync::CancellationToken::new();
        cancel.cancel();
        let started = std::time::Instant::now();
        assert_eq!(
            wait_or_cancel(child, cancel).await.unwrap_err(),
            "signing cancelled"
        );
        assert!(started.elapsed() < std::time::Duration::from_secs(2));
    }
}
