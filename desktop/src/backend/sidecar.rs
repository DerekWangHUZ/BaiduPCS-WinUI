use std::fs::{File, OpenOptions};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::time::{Duration, Instant};

use serde::Deserialize;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
    SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SidecarState {
    Starting,
    Ready { port: u16 },
    Restarting,
    Failed,
}

#[derive(Debug, Clone, Copy)]
pub struct Endpoint {
    pub port: u16,
}

#[derive(Debug, Deserialize)]
struct ReadyFile {
    port: u16,
    build_id: String,
}

pub struct SidecarProcess {
    executable: PathBuf,
    data_root: PathBuf,
    token: String,
    ready_file: PathBuf,
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    job: Option<JobHandle>,
    endpoint: Option<Endpoint>,
    restart_count: u8,
}

struct JobHandle(HANDLE);

impl Drop for JobHandle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

impl SidecarProcess {
    pub fn new(executable: PathBuf, data_root: PathBuf, token: String) -> Self {
        let ready_file = data_root.join("runtime").join("sidecar-ready.json");
        Self {
            executable,
            data_root,
            token,
            ready_file,
            child: None,
            stdin: None,
            job: None,
            endpoint: None,
            restart_count: 0,
        }
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    pub fn endpoint(&self) -> Option<Endpoint> {
        self.endpoint
    }

    pub async fn start(&mut self) -> Result<Endpoint, String> {
        self.launch().await
    }

    async fn launch(&mut self) -> Result<Endpoint, String> {
        self.stop_current().await;
        let _ = std::fs::remove_file(&self.ready_file);
        let runtime_dir = self
            .ready_file
            .parent()
            .ok_or_else(|| "无效的 Sidecar 就绪文件路径".to_string())?;
        std::fs::create_dir_all(runtime_dir).map_err(|error| error.to_string())?;
        std::fs::create_dir_all(self.data_root.join("logs")).map_err(|error| error.to_string())?;

        let log_path = self.data_root.join("logs").join("sidecar.log");
        let stdout = append_file(&log_path)?;
        let stderr = append_file(&log_path)?;

        let mut command = Command::new(&self.executable);
        command
            .current_dir(&self.data_root)
            .env("BAIDUPCS_DESKTOP_MODE", "1")
            .env("BAIDUPCS_DESKTOP_PORT", "0")
            .env("BAIDUPCS_DESKTOP_TOKEN", &self.token)
            .env("BAIDUPCS_DESKTOP_READY_FILE", &self.ready_file)
            .env("BAIDUPCS_DESKTOP_STDIN_SHUTDOWN", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::from(stdout))
            .stderr(Stdio::from(stderr))
            .creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);

        let mut child = command.spawn().map_err(|error| {
            format!("无法启动 Sidecar：{}\n{}", self.executable.display(), error)
        })?;
        self.stdin = child.stdin.take();

        let job = create_kill_on_close_job(&child)?;
        self.job = Some(job);
        self.child = Some(child);

        let deadline = Instant::now() + Duration::from_secs(40);
        while Instant::now() < deadline {
            if let Some(status) = self
                .child
                .as_mut()
                .and_then(|child| child.try_wait().ok())
                .flatten()
            {
                return Err(format!("Sidecar 在就绪前退出：{status}"));
            }
            if let Ok(text) = std::fs::read_to_string(&self.ready_file) {
                if let Ok(info) = serde_json::from_str::<ReadyFile>(&text) {
                    let desktop_build = env!("BAIDUPCS_BUILD_ID");
                    if info.build_id != desktop_build {
                        return Err(format!(
                            "Sidecar 构建标识不匹配：桌面端 {desktop_build}，Sidecar {}。请重新完整构建或重新安装。",
                            info.build_id
                        ));
                    }
                    let endpoint = Endpoint { port: info.port };
                    self.endpoint = Some(endpoint);
                    return Ok(endpoint);
                }
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        Err("等待 Sidecar 就绪超时（40 秒）".into())
    }

    pub async fn has_exited(&mut self) -> bool {
        let Some(child) = self.child.as_mut() else {
            return true;
        };
        matches!(child.try_wait(), Ok(Some(_)))
    }

    pub async fn restart(&mut self) -> Result<Endpoint, String> {
        if self.restart_count >= 2 {
            return Err("Sidecar 连续异常退出，已停止自动重启。请查看日志诊断。".into());
        }
        self.restart_count += 1;
        self.launch().await
    }

    pub async fn shutdown(&mut self) {
        self.stop_current().await;
    }

    async fn stop_current(&mut self) {
        self.endpoint = None;
        self.stdin.take();
        let Some(mut child) = self.child.take() else {
            return;
        };

        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline {
            match child.try_wait() {
                Ok(Some(_)) => return,
                Ok(None) => tokio::time::sleep(Duration::from_millis(100)).await,
                Err(_) => break,
            }
        }
        let _ = child.kill();
        let _ = child.wait();
        let _ = std::fs::remove_file(&self.ready_file);
    }
}

fn append_file(path: &Path) -> Result<File, String> {
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|error| format!("无法打开 Sidecar 日志 {}: {error}", path.display()))
}

fn create_kill_on_close_job(child: &Child) -> Result<JobHandle, String> {
    unsafe {
        let job = CreateJobObjectW(None, None).map_err(|error| error.to_string())?;
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            &info as *const _ as *const core::ffi::c_void,
            std::mem::size_of_val(&info) as u32,
        )
        .map_err(|error| error.to_string())?;
        AssignProcessToJobObject(job, HANDLE(child.as_raw_handle() as _))
            .map_err(|error| error.to_string())?;
        Ok(JobHandle(job))
    }
}
