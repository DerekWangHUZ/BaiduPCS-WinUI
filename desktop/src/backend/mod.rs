mod sidecar;

use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use serde_json::Value;
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};

pub use sidecar::SidecarState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Put,
    Delete,
}

impl Method {
    fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Put => "PUT",
            Self::Delete => "DELETE",
        }
    }
}

#[derive(Debug)]
pub enum Command {
    Request {
        id: u64,
        method: Method,
        path: String,
        body: Option<Value>,
    },
    DownloadToFile {
        id: u64,
        method: Method,
        path: String,
        dest: PathBuf,
    },
    Shutdown,
}

#[derive(Debug)]
pub enum Event {
    State(SidecarState),
    Failed(String),
    Response {
        id: u64,
        result: Result<Value, String>,
    },
    Socket(Value),
    SocketConnected,
}

pub struct BackendClient {
    commands: UnboundedSender<Command>,
    events: UnboundedReceiver<Event>,
    thread: Option<thread::JoinHandle<()>>,
    next_id: u64,
}

impl BackendClient {
    pub fn start(sidecar_path: PathBuf, data_root: PathBuf) -> Self {
        let (command_tx, command_rx) = mpsc::unbounded_channel();
        let (event_tx, event_rx) = mpsc::unbounded_channel();
        let thread = thread::Builder::new()
            .name("baidupcs-backend".into())
            .spawn(move || {
                let runtime = tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(2)
                    .enable_all()
                    .build()
                    .expect("create backend runtime");
                runtime.block_on(run(command_rx, event_tx, sidecar_path, data_root));
            })
            .ok();

        Self {
            commands: command_tx,
            events: event_rx,
            thread,
            next_id: 1,
        }
    }

    pub fn request(&mut self, method: Method, path: impl Into<String>, body: Option<Value>) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        let _ = self.commands.send(Command::Request {
            id,
            method,
            path: path.into(),
            body,
        });
        id
    }

    pub fn download_to_file(
        &mut self,
        method: Method,
        path: impl Into<String>,
        dest: PathBuf,
    ) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        let _ = self.commands.send(Command::DownloadToFile {
            id,
            method,
            path: path.into(),
            dest,
        });
        id
    }

    pub fn try_recv(&mut self) -> Option<Event> {
        self.events.try_recv().ok()
    }
}

impl Drop for BackendClient {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Shutdown);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

async fn run(
    mut commands: UnboundedReceiver<Command>,
    events: UnboundedSender<Event>,
    sidecar_path: PathBuf,
    data_root: PathBuf,
) {
    let token = random_token();
    let mut sidecar = sidecar::SidecarProcess::new(sidecar_path, data_root, token);
    let client = reqwest::Client::builder()
        // The UI assigns per-operation deadlines (QR create/poll/cookie login).
        // Keep the transport alive long enough for the 120-second cookie login
        // budget, while late responses are discarded by the UI state machine.
        .timeout(Duration::from_secs(150))
        .build()
        .expect("create HTTP client");
    let mut websocket: Option<tokio::task::JoinHandle<()>> = None;
    let mut monitor = tokio::time::interval(Duration::from_secs(1));

    match sidecar.start().await {
        Ok(endpoint) => {
            let _ = events.send(Event::State(SidecarState::Ready {
                port: endpoint.port,
            }));
            websocket = Some(start_websocket(
                endpoint.port,
                sidecar.token().to_string(),
                events.clone(),
            ));
        }
        Err(error) => {
            let _ = events.send(Event::Failed(error));
            let _ = events.send(Event::State(SidecarState::Failed));
        }
    }

    loop {
        tokio::select! {
            command = commands.recv() => {
                let Some(command) = command else {
                    break;
                };
                match command {
                    Command::Request { id, method, path, body } => {
                        // 每个请求独立执行。二维码状态轮询这类外部请求可能长时间
                        // 无响应；若在命令循环里串行 await，会把登录等后续请求
                        // 一起堵住（UI 表现为点击后一直无反馈）。响应仍按 id 由
                        // 前端匹配，完成顺序不影响状态机。
                        let client = client.clone();
                        let endpoint = sidecar.endpoint();
                        let token = sidecar.token().to_string();
                        let events = events.clone();
                        tokio::spawn(async move {
                            let result = execute_request(
                                &client,
                                endpoint,
                                &token,
                                method,
                                &path,
                                body,
                            )
                            .await;
                            let _ = events.send(Event::Response { id, result });
                        });
                    }
                    Command::DownloadToFile {
                        id,
                        method,
                        path,
                        dest,
                    } => {
                        let client = client.clone();
                        let endpoint = sidecar.endpoint();
                        let token = sidecar.token().to_string();
                        let events = events.clone();
                        tokio::spawn(async move {
                            let result = execute_download_to_file(
                                &client, endpoint, &token, method, &path, &dest,
                            )
                            .await;
                            let _ = events.send(Event::Response { id, result });
                        });
                    }
                    Command::Shutdown => break,
                }
            }
            _ = monitor.tick() => {
                if sidecar.has_exited().await {
                    if let Some(task) = websocket.take() {
                        task.abort();
                    }
                    let _ = events.send(Event::State(SidecarState::Restarting));
                    match sidecar.restart().await {
                        Ok(endpoint) => {
                            let _ = events.send(Event::State(SidecarState::Ready { port: endpoint.port }));
                            websocket = Some(start_websocket(
                                endpoint.port,
                                sidecar.token().to_string(),
                                events.clone(),
                            ));
                        }
                        Err(error) => {
                            let _ = events.send(Event::Failed(error));
                            let _ = events.send(Event::State(SidecarState::Failed));
                        }
                    }
                }
            }
        }
    }

    if let Some(task) = websocket {
        task.abort();
    }
    sidecar.shutdown().await;
}

async fn execute_request(
    client: &reqwest::Client,
    endpoint: Option<sidecar::Endpoint>,
    token: &str,
    method: Method,
    path: &str,
    body: Option<Value>,
) -> Result<Value, String> {
    let Some(endpoint) = endpoint else {
        return Err("Sidecar 尚未就绪".into());
    };
    let url = format!("http://127.0.0.1:{}/api/v1{}", endpoint.port, path);
    let mut request = client
        .request(method.as_str().parse().unwrap(), url)
        .header("X-BaiduPCS-Desktop-Token", token);
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request.send().await.map_err(|error| error.to_string())?;
    let status = response.status();
    let text = response.text().await.map_err(|error| error.to_string())?;
    let value: Value = serde_json::from_str(&text).map_err(|_| {
        if status.is_success() {
            format!("响应不是有效 JSON（HTTP {status}）")
        } else {
            format!("HTTP {status}: {text}")
        }
    })?;

    if !status.is_success() {
        let message = value
            .get("error")
            .or_else(|| value.get("message"))
            .and_then(Value::as_str)
            .unwrap_or("请求失败");
        return Err(format!("HTTP {status}: {message}"));
    }
    Ok(value)
}

async fn execute_download_to_file(
    client: &reqwest::Client,
    endpoint: Option<sidecar::Endpoint>,
    token: &str,
    method: Method,
    path: &str,
    dest: &std::path::Path,
) -> Result<Value, String> {
    let Some(endpoint) = endpoint else {
        return Err("Sidecar 尚未就绪".into());
    };
    let url = format!("http://127.0.0.1:{}/api/v1{}", endpoint.port, path);
    let response = client
        .request(method.as_str().parse().unwrap(), url)
        .header("X-BaiduPCS-Desktop-Token", token)
        .send()
        .await
        .map_err(|error| error.to_string())?;
    let status = response.status();
    let bytes = response.bytes().await.map_err(|error| error.to_string())?;
    if !status.is_success() {
        let text = String::from_utf8_lossy(&bytes);
        return Err(format!("HTTP {status}: {text}"));
    }
    if let Some(parent) = dest.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(dest, &bytes).map_err(|error| format!("写入文件失败: {error}"))?;
    Ok(serde_json::json!({
        "success": true,
        "data": { "path": dest.to_string_lossy(), "bytes": bytes.len() }
    }))
}

fn start_websocket(
    port: u16,
    token: String,
    events: UnboundedSender<Event>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        use futures_util::{SinkExt, StreamExt};
        use tokio_tungstenite::tungstenite::client::IntoClientRequest;
        use tokio_tungstenite::tungstenite::Message;

        loop {
            let request = format!("ws://127.0.0.1:{port}/api/v1/ws");
            let Ok(mut request) = request.into_client_request() else {
                return;
            };
            request.headers_mut().insert(
                "X-BaiduPCS-Desktop-Token",
                token.parse().expect("valid token header"),
            );
            if let Ok((mut socket, _)) = tokio_tungstenite::connect_async(request).await {
                let _ = events.send(Event::SocketConnected);
                let _ = socket
                    .send(Message::Text(
                        r#"{"type":"subscribe","subscriptions":["*","budget"]}"#.into(),
                    ))
                    .await;
                let mut heartbeat = tokio::time::interval(Duration::from_secs(20));
                loop {
                    tokio::select! {
                        _ = heartbeat.tick() => {
                            let ping = format!(
                                r#"{{"type":"ping","timestamp":{}}}"#,
                                chrono::Utc::now().timestamp_millis()
                            );
                            if socket.send(Message::Text(ping)).await.is_err() {
                                break;
                            }
                        }
                        message = socket.next() => {
                            match message {
                                Some(Ok(Message::Text(text))) => {
                                    if let Ok(value) = serde_json::from_str::<Value>(&text) {
                                        let _ = events.send(Event::Socket(value));
                                    }
                                }
                                Some(Ok(Message::Ping(payload))) => {
                                    let _ = socket.send(Message::Pong(payload)).await;
                                }
                                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                                _ => {}
                            }
                        }
                    }
                }
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
    })
}

fn random_token() -> String {
    use rand::RngCore;
    let mut bytes = [0_u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
