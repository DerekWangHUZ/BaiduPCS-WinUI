use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde_json::{json, Value};

const VERSION: &str = env!("BAIDUPCS_PRODUCT_VERSION");
const BUILD_ID: &str = env!("BAIDUPCS_BUILD_ID");
const QR_PNG: &str =
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAusB9Wl5WQAAAABJRU5ErkJggg==";

#[derive(Default)]
struct FixtureState {
    authenticated: bool,
    qr_polls: usize,
}

fn main() {
    let token = std::env::var("BAIDUPCS_DESKTOP_TOKEN").unwrap_or_default();
    let ready = std::env::var_os("BAIDUPCS_DESKTOP_READY_FILE").map(PathBuf::from);
    let scenario = std::env::var("BAIDUPCS_FIXTURE_SCENARIO").unwrap_or_else(|_| "normal".into());
    let shutdown = Arc::new(AtomicBool::new(false));
    let state = Arc::new(Mutex::new(FixtureState::default()));
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind fixture backend");
    listener
        .set_nonblocking(true)
        .expect("set fixture listener nonblocking");
    let port = listener.local_addr().expect("fixture local addr").port();
    if let Some(path) = ready {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let temp = path.with_extension("tmp");
        let body = json!({
            "pid": std::process::id(),
            "port": port,
            "version": VERSION,
            "build_id": BUILD_ID,
        })
        .to_string();
        std::fs::write(&temp, body).expect("write fixture ready file");
        std::fs::rename(&temp, &path).expect("publish fixture ready file");
    }

    if std::env::var("BAIDUPCS_DESKTOP_STDIN_SHUTDOWN").as_deref() == Ok("1") {
        let shutdown = Arc::clone(&shutdown);
        thread::spawn(move || {
            let mut buffer = [0_u8; 64];
            let mut stdin = std::io::stdin();
            loop {
                match stdin.read(&mut buffer) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {}
                }
            }
            shutdown.store(true, Ordering::SeqCst);
        });
    }

    eprintln!("fixture backend listening on 127.0.0.1:{port} ({scenario})");
    while !shutdown.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((stream, _)) => {
                let token = token.clone();
                let scenario = scenario.clone();
                let state = Arc::clone(&state);
                thread::spawn(move || {
                    let _ = handle(stream, &token, &scenario, &state);
                });
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(50));
            }
            Err(_) => break,
        }
    }
}

fn handle(
    mut stream: TcpStream,
    token: &str,
    scenario: &str,
    state: &Arc<Mutex<FixtureState>>,
) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut head = Vec::new();
    let mut byte = [0_u8; 1];
    while head.len() < 64 * 1024 {
        if stream.read(&mut byte)? == 0 {
            break;
        }
        head.push(byte[0]);
        if head.ends_with(b"\r\n\r\n") {
            break;
        }
    }
    let text = String::from_utf8_lossy(&head);
    let mut lines = text.split("\r\n");
    let request = lines.next().unwrap_or_default();
    let mut parts = request.split_whitespace();
    let method = parts.next().unwrap_or("GET");
    let path = parts.next().unwrap_or("/");
    eprintln!("fixture request: {method} {path}");
    let headers: Vec<String> = lines.map(|line| line.to_ascii_lowercase()).collect();
    if path.starts_with("/api/v1/ws") {
        return serve_websocket(stream, scenario);
    }
    if path != "/health" {
        let authorized = headers.iter().any(|line| {
            line.starts_with("x-baidupcs-desktop-token:")
                && line.contains(&token.to_ascii_lowercase())
        });
        if token.is_empty() || !authorized {
            return respond_json(
                &mut stream,
                401,
                json!({"error": "missing or invalid desktop token"}),
            );
        }
    }
    if scenario == "error" && path != "/health" {
        return respond_json(
            &mut stream,
            500,
            json!({"error": "fixture backend error scenario"}),
        );
    }
    let content_length = headers
        .iter()
        .find_map(|line| line.strip_prefix("content-length:"))
        .and_then(|value| value.trim().parse::<usize>().ok())
        .unwrap_or(0);
    if content_length > 0 {
        let mut body = vec![0_u8; content_length];
        stream.read_exact(&mut body)?;
    }
    let route = path.split('?').next().unwrap_or(path);
    if route == "/api/v1/auth/qrcode/generate" {
        let response = if scenario == "login-qr-create-failure" {
            api_error("fixture QR generation failed")
        } else {
            api_success(json!({
                "sign": "fixture-sign",
                "image_base64": format!("data:image/png;base64,{QR_PNG}"),
                "qrcode_url": "https://pan.baidu.com/fixture-qr",
                "created_at": 1766100000
            }))
        };
        return respond_json(&mut stream, 200, response);
    }
    if route == "/api/v1/auth/qrcode/status" {
        if scenario == "login-poll-error" {
            return respond_json(&mut stream, 500, json!({"error": "fixture QR poll failed"}));
        }
        let poll = {
            let mut state = state.lock().expect("fixture state");
            state.qr_polls += 1;
            state.qr_polls
        };
        let response = if scenario == "login-delay-poll" && poll <= 2 {
            thread::sleep(Duration::from_secs(4));
            api_success(json!({"status": "waiting"}))
        } else if scenario == "login-qr-failure" {
            api_success(json!({"status": "failed", "reason": "fixture rejected the scan"}))
        } else if scenario == "login-qr-success" {
            state.lock().expect("fixture state").authenticated = true;
            api_success(json!({
                "status": "success",
                "user": public_user()
            }))
        } else {
            api_success(json!({"status": "waiting"}))
        };
        return respond_json(&mut stream, 200, response);
    }
    if route == "/api/v1/auth/cookie/login" && method == "POST" {
        let response = if scenario == "login-cookie-failure" {
            api_error("fixture rejected the Cookie")
        } else {
            state.lock().expect("fixture state").authenticated = true;
            api_success(public_user())
        };
        return respond_json(&mut stream, 200, response);
    }

    let data = match route {
        "/health" => json!({"status": "ok", "service": "fixture"}),
        "/api/v1/accounts/list" => {
            let authenticated = state.lock().expect("fixture state").authenticated;
            let visible = scenario == "normal"
                || (authenticated && scenario != "login-accounts-refresh-failure");
            if visible {
                fixture_accounts()
            } else {
                json!({"accounts": [], "active_uid": null})
            }
        }
        "/api/v1/config" => fixture_config(),
        "/api/v1/tasks/summary" => envelope(json!({
            "download": {"total": 1, "completed": 0, "failed": 0, "remaining": 1, "active": 1, "total_bytes": 1048576, "done_bytes": 524288, "speed": 65536, "scanning": false},
            "upload": {"total": 0, "completed": 0, "failed": 0, "remaining": 0, "active": 0, "total_bytes": 0, "done_bytes": 0, "speed": 0, "scanning": false}
        })),
        "/api/v1/files" => envelope(json!({
            "list": [
                {"fs_id": 1, "path": "/样例目录", "server_filename": "样例目录", "size": 0, "isdir": 1, "server_mtime": 1766000000, "is_encrypted": false, "is_encrypted_folder": false},
                {"fs_id": 2, "path": "/示例文件.txt", "server_filename": "示例文件.txt", "size": 4096, "isdir": 0, "server_mtime": 1766000100, "is_encrypted": false, "is_encrypted_folder": false}
            ],
            "dir": "/", "page": 1, "total": 2, "has_more": false
        })),
        "/api/v1/files/search" => envelope(json!({"list": [], "has_more": false})),
        "/api/v1/local-files" => envelope(json!({
            "entries": [
                {"id": "dir-1", "name": "样例目录", "entryType": "directory", "size": null,
                 "updatedAt": "2025-12-18T03:33:00Z", "path": "C:\\Users\\Public\\fixture\\样例目录"},
                {"id": "file-1", "name": "本地示例.txt", "entryType": "file", "size": 2048,
                 "updatedAt": "2025-12-18T03:35:00Z", "path": "C:\\Users\\Public\\fixture\\本地示例.txt"}
            ],
            "currentPath": "C:\\Users\\Public\\fixture",
            "parentPath": "C:\\Users\\Public",
            "total": 2,
            "hasMore": false
        })),
        "/api/v1/downloads" | "/api/v1/downloads/all" => envelope(json!([
            {
                "type": "file",
                "id": "dl-1", "file_name": "示例文件.txt", "status": "downloading",
                "progress": 50.0, "downloaded_size": 524288, "total_size": 1048576,
                "speed": 65536, "local_path": "C:\\Users\\Public\\fixture\\示例文件.txt",
                "remote_path": "/示例文件.txt", "owner_uid": 10001
            },
            {
                "type": "folder",
                "id": "fld-1", "name": "样例文件夹", "remote_root": "/样例文件夹",
                "local_root": "C:\\Users\\Public\\fixture\\样例文件夹",
                "status": "paused", "downloaded_size": 2097152, "total_size": 4194304,
                "completed_files": 2, "total_files": 4, "skipped_count": 1,
                "speed": 0, "owner_uid": 10001
            }
        ])),
        "/api/v1/uploads" => envelope(json!([{
            "id": "up-1", "file_name": "fixture.bin", "status": "uploading",
            "progress": 20.0, "uploaded_size": 200, "total_size": 1000,
            "speed": 100, "local_path": "C:\\fixture.bin",
            "remote_path": "/fixture.bin", "owner_uid": 10001
        }])),
        "/api/v1/transfers" => envelope(json!([{
            "id": "tr-1", "share_url": "https://pan.baidu.com/s/fixture", "status": "completed",
            "progress": 100.0, "total_size": 1, "save_path": "/转存", "owner_uid": 10001
        }])),
        "/api/v1/downloads/folders" => envelope(json!([])),
        "/api/v1/share-sync/subscriptions" => envelope(json!([{
            "id": "sub-1", "owner_uid": 10001, "name": "样例订阅",
            "share_url": "https://pan.baidu.com/s/fixture", "password": "1234",
            "include_paths": [], "exclude_patterns": ["*.tmp"], "targets": [
                {"kind": "netdisk", "remote_path": "/同步", "save_fs_id": 0},
                {"kind": "local", "local_path": "C:\\fixture\\sync", "mode": "transfer_and_download"}
            ],
            "conflict_strategy": "overwrite", "delete_missing": false,
            "poll_config": {"enabled": true, "mode": "interval", "interval_secs": 1800},
            "enabled": true, "link_invalid": false,
            "created_at": "2026-12-01T00:00:00Z", "updated_at": "2026-12-01T00:00:00Z"
        }])),
        "/api/v1/autobackup/configs" => envelope(json!([{
            "id": "bak-1", "name": "样例备份", "direction": "upload",
            "local_path": "C:\\fixture", "remote_path": "/备份", "enabled": true,
            "watch_config": {"enabled": true, "debounce_ms": 3000},
            "poll_config": {"enabled": true, "mode": "interval", "interval_minutes": 30},
            "filter_config": {"include_extensions": [], "exclude_extensions": [], "exclude_directories": []}
        }])),
        "/api/v1/cloud-dl/tasks" => envelope(json!({"tasks": [{
            "task_id": 9001, "task_name": "离线样例", "status_text": "下载中",
            "file_size": 1048576, "finished_size": 524288,
            "source_url": "https://example.com/fixture.iso", "save_path": "/离线"
        }]})),
        "/api/v1/shares" => envelope(json!({
            "list": [{
                "shareId": 5001, "shortlink": "https://pan.baidu.com/s/fixture",
                "status": 0, "typicalPath": "/示例文件.txt", "expiredType": 1,
                "expiredTime": 0, "viewCount": 12, "downloadCount": 3, "transferCount": 1
            }],
            "has_more": false, "page": 1, "count": 1
        })),
        "/api/v1/encryption/status" => envelope(json!({
            "enabled": true, "has_key": true, "algorithm": "Aes256Gcm"
        })),
        "/api/v1/budget" => envelope(json!({
            "machine_budget_download": 32,
            "machine_budget_upload": 32,
            "per_account": [{
                "uid": 10001,
                "vip_cap_download": 16,
                "base_download": 16,
                "used_download": 2,
                "vip_cap_upload": 16,
                "base_upload": 16,
                "used_upload": 0
            }]
        })),
        "/api/v1/autobackup/status" => envelope(json!({
            "config_count": 1,
            "active_task_count": 0,
            "watcher_running": true,
            "watched_path_count": 1,
            "poll_schedule_count": 1,
            "encryption_enabled": true
        })),
        "/api/v1/system/watch-capability" => envelope(json!({
            "platform": "windows",
            "backend": "ReadDirectoryChangesW",
            "available": true
        })),
        "/api/v1/proxy/status" => envelope(json!({
            "status": "normal",
            "flap_count": 0,
            "next_probe_in_secs": null
        })),
        "/api/v1/files/download" => envelope(json!({
            "fs_id": 2,
            "url": "https://d.pcs.baidu.com/fixture/example.txt"
        })),
        _ if method == "GET" && path.starts_with("/api/v1/autobackup/configs/") => {
            envelope(json!({"tasks": []}))
        }
        _ if method == "GET" && path.starts_with("/api/v1/autobackup/tasks/") => {
            envelope(json!({"file_tasks": [], "total": 0, "page": 1, "page_size": 200}))
        }
        _ if method == "GET" && path.starts_with("/api/v1/share-sync/subscriptions/") => {
            envelope(json!({"runs": []}))
        }
        _ if method == "GET" && path.starts_with("/api/v1/cloud-dl/tasks/") => {
            envelope(json!({"task_id": 9001, "status_text": "下载中"}))
        }
        _ if method == "GET" && path.starts_with("/api/v1/shares/") => {
            envelope(json!({"pwd": "1234", "shorturl": "https://pan.baidu.com/s/fixture"}))
        }
        _ => envelope(json!({ "fixture": true, "path": path, "method": method })),
    };
    respond_json(&mut stream, 200, data)
}

fn serve_websocket(mut stream: TcpStream, scenario: &str) -> std::io::Result<()> {
    use tokio_tungstenite::tungstenite::Message;
    let mut socket = tokio_tungstenite::tungstenite::accept(stream.try_clone()?)
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error.to_string()))?;
    let mut snapshot = json!({
        "type": "snapshot",
        "data": {
            "downloads": [],
            "uploads": [],
            "transfers": [],
            "folders": []
        }
    });
    if scenario == "empty" {
        snapshot["data"] = json!({"downloads": [], "uploads": [], "transfers": [], "folders": []});
    }
    socket
        .send(Message::Text(snapshot.to_string()))
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::BrokenPipe, error.to_string()))?;
    if scenario == "events" {
        for index in 0..30 {
            thread::sleep(Duration::from_secs(2));
            let event = json!({
                "type": "event",
                "event_type": "download_progress",
                "data": {
                    "task_id": "dl-1",
                    "progress": (index * 3).min(100),
                    "downloaded_size": index * 32768,
                    "total_size": 1048576,
                    "speed": 65536,
                    "status": "downloading"
                }
            });
            if socket.send(Message::Text(event.to_string())).is_err() {
                break;
            }
        }
    } else {
        // Keep the fixture WebSocket alive until the client disconnects instead of
        // closing immediately and triggering a 2-second reconnect storm.
        loop {
            match socket.read() {
                Ok(Message::Close(_)) | Err(_) => break,
                Ok(Message::Ping(payload)) => {
                    let _ = socket.send(Message::Pong(payload));
                }
                _ => {}
            }
        }
    }
    let _ = socket.close(None);
    let _ = stream.write_all(b"");
    Ok(())
}

fn envelope(data: Value) -> Value {
    json!({"success": true, "data": data})
}

fn api_success(data: Value) -> Value {
    json!({"code": 0, "message": "Success", "data": data})
}

fn api_error(message: &str) -> Value {
    json!({"code": 400, "message": message})
}

fn public_user() -> Value {
    json!({
        "uid": 10001,
        "username": "fixture-user",
        "nickname": "测试账号",
        "vip_type": 2,
        "vip_level": 3,
        "total_space": 2199023255552_i64,
        "used_space": 53687091200_i64
    })
}

fn fixture_accounts() -> Value {
    json!({
        "accounts": [{
            "uid": 10001,
            "username": "fixture-user",
            "nickname": "测试账号",
            "vip_type": 2,
            "vip_level": 3,
            "is_active": true,
            "login_time": 1766100000,
            "total_space": 2199023255552_i64,
            "used_space": 53687091200_i64,
            "custom_config": {}
        }],
        "active_uid": 10001
    })
}

fn fixture_config() -> Value {
    envelope(json!({
        "download": {
            "download_dir": "C:\\Users\\Public\\fixture\\downloads",
            "max_global_threads": 8,
            "chunk_size_mb": 4,
            "max_concurrent_tasks": 3
        },
        "upload": {"max_global_threads": 8, "chunk_size_mb": 4, "max_concurrent_tasks": 3},
        "conflict_strategy": {"default_upload_strategy": "smart_dedup", "default_download_strategy": "overwrite"},
        "share_direct_download": {"temp_dir": "/.bpr_share_temp/"},
        "network": {"proxy": {"proxy_type": "none", "host": "", "port": 0, "allow_fallback": true}},
        "notification": {"enabled": false, "events": {"download_completed": true, "transfer_completed": true, "share_sync_updated": true, "backup_completed": true}, "gotify": {"enabled": false}, "webhook": {"enabled": false, "method": "POST"}},
        "share_sync": {"exclude_preset_rules": [], "exclude_regex_preset_rules": []},
        "ui": {"remember_netdisk_path": true, "account_quick_bar": false, "highlight_dead_shares": true}
    }))
}

fn respond_json(stream: &mut TcpStream, status: u16, body: Value) -> std::io::Result<()> {
    let body = body.to_string();
    let response = format!(
        "HTTP/1.1 {status} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        if status == 200 { "OK" } else { "Error" },
        body.len(),
        body
    );
    stream.write_all(response.as_bytes())
}
