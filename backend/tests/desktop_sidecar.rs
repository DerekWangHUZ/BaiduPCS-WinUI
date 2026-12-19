#![cfg(windows)]

use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use futures::StreamExt;

fn token() -> String {
    "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".to_string()
}

struct ChildGuard(Option<Child>);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

async fn wait_ready(child: &mut Child, ready_file: &std::path::Path) -> serde_json::Value {
    let deadline = Instant::now() + Duration::from_secs(40);
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            panic!("sidecar exited before ready: {status}");
        }
        if let Ok(text) = tokio::fs::read_to_string(ready_file).await {
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) {
                if value
                    .get("port")
                    .and_then(serde_json::Value::as_u64)
                    .is_some()
                {
                    return value;
                }
            }
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for sidecar ready file"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn desktop_sidecar_contract() {
    let temp = tempfile::tempdir().unwrap();
    let ready_file = temp.path().join("sidecar-ready.json");
    let local_app_data = temp.path().join("local-app-data");
    let user_profile = temp.path().join("profile");
    tokio::fs::create_dir_all(&local_app_data).await.unwrap();
    tokio::fs::create_dir_all(&user_profile).await.unwrap();

    let executable = env!("CARGO_BIN_EXE_baidu-netdisk-rust");
    let child = Command::new(executable)
        .current_dir(temp.path())
        .env("LOCALAPPDATA", &local_app_data)
        .env("USERPROFILE", &user_profile)
        .env("BAIDUPCS_DESKTOP_MODE", "1")
        .env("BAIDUPCS_DESKTOP_PORT", "0")
        .env("BAIDUPCS_DESKTOP_TOKEN", token())
        .env("BAIDUPCS_DESKTOP_READY_FILE", &ready_file)
        .env("BAIDUPCS_DESKTOP_STDIN_SHUTDOWN", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut guard = ChildGuard(Some(child));
    let child = guard.0.as_mut().unwrap();

    let ready = wait_ready(child, &ready_file).await;
    let port = ready
        .get("port")
        .and_then(serde_json::Value::as_u64)
        .unwrap();
    assert_eq!(
        ready.get("pid").and_then(serde_json::Value::as_u64),
        Some(child.id() as u64)
    );
    assert!(ready
        .get("version")
        .and_then(serde_json::Value::as_str)
        .is_some());
    assert_eq!(
        ready.get("build_id").and_then(serde_json::Value::as_str),
        Some(env!("BAIDUPCS_BUILD_ID"))
    );
    assert!(!ready.to_string().contains("token"));

    let client = reqwest::Client::new();
    let health = client
        .get(format!("http://127.0.0.1:{port}/health"))
        .send()
        .await
        .unwrap();
    assert!(health.status().is_success());

    let denied = client
        .get(format!("http://127.0.0.1:{port}/api/v1/config"))
        .send()
        .await
        .unwrap();
    assert_eq!(denied.status(), reqwest::StatusCode::UNAUTHORIZED);

    let wrong = client
        .get(format!("http://127.0.0.1:{port}/api/v1/config"))
        .header("X-BaiduPCS-Desktop-Token", "wrong")
        .send()
        .await
        .unwrap();
    assert_eq!(wrong.status(), reqwest::StatusCode::UNAUTHORIZED);

    let allowed = client
        .get(format!("http://127.0.0.1:{port}/api/v1/config"))
        .header("X-BaiduPCS-Desktop-Token", token())
        .send()
        .await
        .unwrap();
    assert!(allowed.status().is_success());

    use tokio_tungstenite::tungstenite::client::IntoClientRequest;
    let mut request = format!("ws://127.0.0.1:{port}/api/v1/ws")
        .into_client_request()
        .unwrap();
    request
        .headers_mut()
        .insert("X-BaiduPCS-Desktop-Token", token().parse().unwrap());
    let (mut socket, _) = tokio::time::timeout(
        Duration::from_secs(10),
        tokio_tungstenite::connect_async(request),
    )
    .await
    .expect("websocket handshake timed out")
    .expect("websocket handshake failed");
    let first = tokio::time::timeout(Duration::from_secs(10), socket.next())
        .await
        .expect("websocket greeting timed out");
    assert!(first.is_some());

    drop(child.stdin.take());
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            assert!(status.success(), "sidecar exited with {status}");
            break;
        }
        assert!(
            Instant::now() < deadline,
            "sidecar did not shut down after stdin closed"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(!ready_file.exists(), "ready file was not removed");
    guard.0.take();
}
