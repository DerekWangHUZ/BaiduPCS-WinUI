//! Native desktop sidecar support.
//!
//! Desktop mode is deliberately opt-in. It never trusts an address supplied by
//! the renderer: the process always listens on loopback and uses an ephemeral
//! port. The launcher passes a random token through the environment, and the
//! backend only publishes the selected port through a local ready file.

use axum::{
    extract::{Request, State},
    http::{header, HeaderName, StatusCode},
    middleware::Next,
    response::Response,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const TOKEN_HEADER: HeaderName = HeaderName::from_static("x-baidupcs-desktop-token");
pub const DESKTOP_MODE_ENV: &str = "BAIDUPCS_DESKTOP_MODE";
pub const DESKTOP_PORT_ENV: &str = "BAIDUPCS_DESKTOP_PORT";
pub const DESKTOP_TOKEN_ENV: &str = "BAIDUPCS_DESKTOP_TOKEN";
pub const DESKTOP_READY_FILE_ENV: &str = "BAIDUPCS_DESKTOP_READY_FILE";
pub const DESKTOP_STDIN_SHUTDOWN_ENV: &str = "BAIDUPCS_DESKTOP_STDIN_SHUTDOWN";

/// Information written after the HTTP listener has been bound.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReadyInfo {
    pub pid: u32,
    pub port: u16,
    pub version: String,
    pub build_id: String,
}

#[derive(Clone)]
pub struct DesktopRuntime {
    token: String,
    ready_file: PathBuf,
    stdin_shutdown: bool,
    port: u16,
}

impl std::fmt::Debug for DesktopRuntime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DesktopRuntime")
            .field("ready_file", &self.ready_file)
            .field("stdin_shutdown", &self.stdin_shutdown)
            .field("port", &self.port)
            .finish_non_exhaustive()
    }
}

impl DesktopRuntime {
    pub fn from_env() -> anyhow::Result<Option<Self>> {
        if !is_desktop_mode() {
            return Ok(None);
        }

        let token = std::env::var(DESKTOP_TOKEN_ENV)
            .map_err(|_| anyhow::anyhow!("{DESKTOP_TOKEN_ENV} is required in desktop mode"))?;
        if token.len() < 32 {
            anyhow::bail!("{DESKTOP_TOKEN_ENV} must contain at least 32 characters");
        }

        let ready_file = std::env::var(DESKTOP_READY_FILE_ENV)
            .map(PathBuf::from)
            .map_err(|_| anyhow::anyhow!("{DESKTOP_READY_FILE_ENV} is required in desktop mode"))?;
        if !ready_file.is_absolute() {
            anyhow::bail!("{DESKTOP_READY_FILE_ENV} must be an absolute path");
        }

        let port = std::env::var(DESKTOP_PORT_ENV)
            .ok()
            .filter(|value| !value.trim().is_empty())
            .map(|value| value.parse::<u16>())
            .transpose()
            .map_err(|_| anyhow::anyhow!("{DESKTOP_PORT_ENV} must be a valid port"))?
            .unwrap_or(0);

        Ok(Some(Self {
            token,
            ready_file,
            stdin_shutdown: env_flag(DESKTOP_STDIN_SHUTDOWN_ENV),
            port,
        }))
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn stdin_shutdown(&self) -> bool {
        self.stdin_shutdown
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    /// Atomically publish `{pid,port,version}`. The token is never persisted.
    pub async fn publish_ready(&self, port: u16) -> std::io::Result<()> {
        let info = ReadyInfo {
            pid: std::process::id(),
            port,
            version: env!("BAIDUPCS_PRODUCT_VERSION").to_string(),
            build_id: env!("BAIDUPCS_BUILD_ID").to_string(),
        };
        let bytes = serde_json::to_vec(&info).map_err(std::io::Error::other)?;
        crate::common::write_atomic(&self.ready_file, bytes).await
    }

    pub fn remove_ready_file(&self) {
        let _ = std::fs::remove_file(&self.ready_file);
    }

    pub fn data_root() -> PathBuf {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("USERPROFILE").map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("."))
            .join("BaiduPCS-Rust")
    }

    pub fn default_download_dir() -> PathBuf {
        let preferred = std::env::var_os("USERPROFILE")
            .map(PathBuf::from)
            .map(|profile| profile.join("Downloads").join("BaiduPCS"));
        match preferred {
            Some(path) if std::fs::create_dir_all(&path).is_ok() => path,
            _ => {
                let fallback = Self::data_root().join("downloads");
                let _ = std::fs::create_dir_all(&fallback);
                fallback
            }
        }
    }

    /// Create the standard per-user layout before the backend initializes.
    pub fn prepare_data_root(&self) -> std::io::Result<PathBuf> {
        let root = Self::data_root();
        for dir in [
            root.clone(),
            root.join("config"),
            root.join("config").join("temp"),
            root.join("logs"),
            root.join("wal"),
            root.join("data"),
        ] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(root)
    }

    pub fn ready_file(&self) -> &Path {
        &self.ready_file
    }
}

pub fn is_desktop_mode() -> bool {
    env_flag(DESKTOP_MODE_ENV)
}

fn env_flag(name: &str) -> bool {
    matches!(
        std::env::var(name).ok().as_deref(),
        Some("1") | Some("true") | Some("TRUE") | Some("yes") | Some("YES")
    )
}

/// Constant-time header comparison, kept local to avoid another dependency.
fn token_matches(expected: &str, provided: Option<&str>) -> bool {
    let Some(provided) = provided else {
        return false;
    };
    let a = expected.as_bytes();
    let b = provided.as_bytes();
    let mut diff = a.len() ^ b.len();
    let len = a.len().max(b.len());
    for index in 0..len {
        let left = *a.get(index).unwrap_or(&0);
        let right = *b.get(index).unwrap_or(&0);
        diff |= usize::from(left ^ right);
    }
    diff == 0
}

/// Authentication middleware for every `/api/v1` request. `/health` is mounted
/// outside this router, so launcher readiness probes remain unauthenticated.
pub async fn desktop_token_middleware(
    State(expected): State<String>,
    request: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    let provided = request
        .headers()
        .get(TOKEN_HEADER)
        .or_else(|| request.headers().get(header::AUTHORIZATION))
        .and_then(|value| value.to_str().ok())
        .map(|value| value.strip_prefix("Bearer ").unwrap_or(value));

    if !token_matches(&expected, provided) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    Ok(next.run(request).await)
}

/// Wait for the launcher to close stdin. Ctrl+C remains a development fallback.
pub async fn wait_for_shutdown() -> &'static str {
    use tokio::io::AsyncReadExt;

    let mut stdin = tokio::io::stdin();
    let mut buffer = [0_u8; 64];
    tokio::select! {
        _ = tokio::signal::ctrl_c() => "Ctrl+C",
        _ = async {
            loop {
                match stdin.read(&mut buffer).await {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {}
                }
            }
        } => "parent shutdown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_compare_rejects_missing_and_prefixes() {
        assert!(token_matches("0123456789abcdef", Some("0123456789abcdef")));
        assert!(!token_matches("0123456789abcdef", Some("0123456789abcde")));
        assert!(!token_matches("0123456789abcdef", None));
    }

    #[test]
    fn ready_json_contains_no_token() {
        let info = ReadyInfo {
            pid: 42,
            port: 34567,
            version: "0.26.1219.0".into(),
            build_id: "test-build".into(),
        };
        let text = serde_json::to_string(&info).unwrap();
        assert!(text.contains("\"pid\":42"));
        assert!(text.contains("\"port\":34567"));
        assert!(!text.contains("token"));
    }
}
