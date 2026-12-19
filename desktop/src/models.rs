use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Deserialize, Default)]
#[allow(dead_code)]
pub struct AccountSummary {
    pub uid: u64,
    pub username: String,
    pub nickname: Option<String>,
    pub avatar_url: Option<String>,
    pub vip_type: Option<u32>,
    pub vip_level: Option<u32>,
    #[serde(default)]
    pub is_active: bool,
    #[serde(default)]
    pub login_time: i64,
    pub total_space: Option<u64>,
    pub used_space: Option<u64>,
    #[serde(default)]
    pub custom_config: Value,
}

impl AccountSummary {
    pub fn display_name(&self) -> &str {
        self.nickname.as_deref().unwrap_or(&self.username)
    }

    pub fn vip_label(&self) -> &'static str {
        match self.vip_type.unwrap_or(0) {
            2 => "SVIP",
            1 => "VIP",
            _ => "普通用户",
        }
    }
}

pub fn other_accounts(
    accounts: &[AccountSummary],
    active_uid: Option<u64>,
) -> Vec<&AccountSummary> {
    accounts
        .iter()
        .filter(|account| Some(account.uid) != active_uid)
        .collect()
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct AccountsResponse {
    #[serde(default)]
    pub accounts: Vec<AccountSummary>,
    pub active_uid: Option<u64>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[allow(dead_code)]
pub struct QrCode {
    pub sign: String,
    pub image_base64: String,
    pub qrcode_url: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[allow(dead_code)]
pub struct PublicUserInfo {
    pub uid: u64,
    pub username: String,
    pub nickname: Option<String>,
    pub vip_type: Option<u32>,
    pub vip_level: Option<u32>,
    pub total_space: Option<u64>,
    pub used_space: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "status", rename_all = "lowercase")]
pub enum QrStatus {
    Waiting,
    Scanned,
    Success { user: PublicUserInfo },
    Expired,
    Failed { reason: String },
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
pub struct FileItem {
    pub fs_id: u64,
    pub path: String,
    pub server_filename: String,
    pub size: u64,
    pub isdir: i32,
    #[serde(default)]
    pub server_mtime: i64,
    #[serde(default)]
    pub is_encrypted: bool,
    #[serde(default)]
    pub is_encrypted_folder: bool,
    pub original_name: Option<String>,
    pub original_size: Option<u64>,
}

impl FileItem {
    pub fn is_dir(&self) -> bool {
        self.isdir == 1
    }

    pub fn display_name(&self) -> &str {
        self.original_name
            .as_deref()
            .unwrap_or(&self.server_filename)
    }

    pub fn display_size(&self) -> u64 {
        self.original_size.unwrap_or(self.size)
    }
}

pub fn selected_file_paths(files: &[FileItem], selected: &HashSet<u64>) -> Vec<String> {
    files
        .iter()
        .filter(|file| selected.contains(&file.fs_id))
        .map(|file| file.path.clone())
        .collect()
}

#[derive(Debug, Clone, Deserialize, Default)]
#[allow(dead_code)]
pub struct FileListData {
    #[serde(default)]
    pub list: Vec<FileItem>,
    #[serde(default)]
    pub dir: String,
    #[serde(default)]
    pub page: u32,
    #[serde(default)]
    pub total: usize,
    #[serde(default)]
    pub has_more: bool,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct LocalEntry {
    pub id: String,
    pub name: String,
    #[serde(rename = "entryType", default)]
    pub entry_type: String,
    pub size: Option<u64>,
    #[serde(rename = "updatedAt", default)]
    pub updated_at: String,
    #[serde(default)]
    pub path: String,
}

impl LocalEntry {
    pub fn is_dir(&self) -> bool {
        self.entry_type == "directory"
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
#[allow(dead_code)]
pub struct LocalListData {
    #[serde(default)]
    pub entries: Vec<LocalEntry>,
    #[serde(rename = "currentPath", default)]
    pub current_path: String,
    #[serde(rename = "parentPath", default)]
    pub parent_path: Option<String>,
    #[serde(default)]
    pub total: usize,
    #[serde(rename = "hasMore", default)]
    pub has_more: bool,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[allow(dead_code)]
pub struct TransferSummary {
    #[serde(default)]
    pub total: u64,
    #[serde(default)]
    pub completed: u64,
    #[serde(default)]
    pub failed: u64,
    #[serde(default)]
    pub remaining: u64,
    #[serde(default)]
    pub active: u64,
    #[serde(default)]
    pub total_bytes: u64,
    #[serde(default)]
    pub done_bytes: u64,
    #[serde(default)]
    pub speed: u64,
    #[serde(default)]
    pub scanning: bool,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct TasksSummary {
    #[serde(default)]
    pub download: TransferSummary,
    #[serde(default)]
    pub upload: TransferSummary,
}

#[derive(Debug, Clone, Default)]
#[allow(dead_code)]
pub struct TaskItem {
    pub id: String,
    pub name: String,
    pub status: String,
    pub progress: f64,
    pub done_bytes: u64,
    pub total_bytes: u64,
    pub speed: u64,
    pub error: Option<String>,
    pub detail: String,
    pub owner_uid: u64,
    pub group_id: Option<String>,
    pub is_backup: bool,
}

impl TaskItem {
    pub fn from_value(value: &Value, kind: TaskKind) -> Option<Self> {
        let object = value.as_object()?;
        let string = |keys: &[&str]| -> Option<String> {
            keys.iter().find_map(|key| {
                object
                    .get(*key)
                    .and_then(Value::as_str)
                    .map(ToOwned::to_owned)
            })
        };
        let u64_value = |keys: &[&str]| -> u64 {
            keys.iter()
                .find_map(|key| object.get(*key).and_then(Value::as_u64))
                .unwrap_or(0)
        };
        let f64_value = |keys: &[&str]| -> f64 {
            keys.iter()
                .find_map(|key| object.get(*key).and_then(Value::as_f64))
                .unwrap_or(0.0)
        };

        let id = string(&["id", "task_id", "folder_id"])
            .or_else(|| u64_value(&["shareId"]).checked_into_string())
            .unwrap_or_default();
        let name = match kind {
            TaskKind::Download => string(&["original_filename"]).or_else(|| {
                string(&["local_path"])
                    .map(|path| path.rsplit(['\\', '/']).next().unwrap_or(&path).to_string())
            }),
            TaskKind::Upload => string(&["local_path"])
                .map(|path| path.rsplit(['\\', '/']).next().unwrap_or(&path).to_string()),
            TaskKind::Transfer => string(&["file_name", "share_url"]),
            TaskKind::Folder => string(&["name", "remote_root"]),
        }
        .or_else(|| string(&["path", "remote_path", "shortlink"]))
        .unwrap_or_else(|| id.clone());

        let done_bytes = u64_value(&["downloaded_size", "uploaded_size", "done_bytes"]);
        let total_bytes = u64_value(&["total_size", "total_bytes"]);
        let mut progress = if total_bytes > 0 {
            done_bytes as f64 * 100.0 / total_bytes as f64
        } else {
            f64_value(&["progress", "decrypt_progress", "encrypt_progress"])
        };
        if let (Some(done), Some(total)) = (
            object.get("transferred_count").and_then(Value::as_u64),
            object.get("total_count").and_then(Value::as_u64),
        ) {
            if total > 0 {
                progress = done as f64 * 100.0 / total as f64;
            }
        }

        let status = string(&["status"]).unwrap_or_else(|| "unknown".into());
        let detail = string(&["error"])
            .or_else(|| string(&["remote_path", "share_url", "local_path"]))
            .unwrap_or_default();

        Some(Self {
            id,
            name,
            status,
            progress: progress.clamp(0.0, 100.0),
            done_bytes,
            total_bytes,
            speed: u64_value(&["speed"]),
            error: string(&["error"]),
            detail,
            owner_uid: u64_value(&["owner_uid", "uid"]),
            group_id: string(&["group_id"]),
            is_backup: object
                .get("is_backup")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskEventEffect {
    Ignored,
    Updated,
    Added,
    Removed,
    NeedsReload,
}

pub fn apply_task_event(
    tasks: &mut Vec<TaskItem>,
    kind: TaskKind,
    event: &Value,
) -> TaskEventEffect {
    let event_type = event
        .get("event_type")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let task_id = event
        .get("task_id")
        .or_else(|| event.get("folder_id"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    if task_id.is_empty() {
        return TaskEventEffect::NeedsReload;
    }

    if event_type == "deleted" {
        let before = tasks.len();
        tasks.retain(|task| task.id != task_id);
        return if tasks.len() == before {
            TaskEventEffect::Ignored
        } else {
            TaskEventEffect::Removed
        };
    }

    let index = tasks.iter().position(|task| task.id == task_id);
    if event_type == "created" {
        if index.is_some() {
            return TaskEventEffect::Ignored;
        }
        let value = {
            let mut value = event.clone();
            if let Some(object) = value.as_object_mut() {
                object.insert("id".into(), Value::String(task_id.to_string()));
            }
            value
        };
        if let Some(mut task) = TaskItem::from_value(&value, kind) {
            if task.status == "unknown" {
                task.status = "pending".into();
            }
            tasks.push(task);
            sort_tasks(tasks);
            return TaskEventEffect::Added;
        }
        return TaskEventEffect::NeedsReload;
    }

    let Some(index) = index else {
        return TaskEventEffect::NeedsReload;
    };
    let task = &mut tasks[index];
    let number = |key: &str| event.get(key).and_then(Value::as_u64);
    let string = |key: &str| event.get(key).and_then(Value::as_str);
    let bool_value = |key: &str| event.get(key).and_then(Value::as_bool);

    if let Some(owner_uid) = number("owner_uid") {
        task.owner_uid = owner_uid;
    }
    if let Some(is_backup) = bool_value("is_backup") {
        task.is_backup = is_backup;
    }

    match event_type {
        "progress" => {
            if let Some(done) = number("downloaded_size").or_else(|| number("uploaded_size")) {
                task.done_bytes = done;
            }
            if let Some(total) = number("total_size") {
                task.total_bytes = total;
            }
            if let Some(speed) = number("speed") {
                task.speed = speed;
            }
            if let Some(progress) = event.get("progress").and_then(Value::as_f64) {
                task.progress = progress.clamp(0.0, 100.0);
            }
            if let Some(status) = string("status") {
                task.status = status.to_string();
            }
            if let (Some(done), Some(total)) = (number("transferred_count"), number("total_count"))
            {
                if total > 0 {
                    task.progress = done as f64 * 100.0 / total as f64;
                }
            }
        }
        "status_changed" => {
            if let Some(status) = string("new_status") {
                task.status = status.to_string();
                if matches!(status, "completed" | "finished") {
                    task.progress = 100.0;
                    task.speed = 0;
                }
            }
            if let Some(error) = string("error") {
                task.error = Some(error.to_string());
                task.detail = error.to_string();
            }
        }
        "completed" => {
            task.status = "completed".into();
            task.progress = 100.0;
            task.speed = 0;
            if let Some(total) = number("total_size") {
                task.total_bytes = total;
                task.done_bytes = total;
            } else if task.total_bytes > 0 {
                task.done_bytes = task.total_bytes;
            }
        }
        "failed" => {
            task.status = "failed".into();
            task.speed = 0;
            if let Some(error) = string("error") {
                task.error = Some(error.to_string());
                task.detail = error.to_string();
            }
        }
        "paused" => task.status = "paused".into(),
        "resumed" => {
            task.status = match kind {
                TaskKind::Download | TaskKind::Folder => "downloading",
                TaskKind::Upload => "uploading",
                TaskKind::Transfer => "transferring",
            }
            .into()
        }
        "encrypt_progress" => {
            task.status = "encrypting".into();
            if let Some(progress) = event.get("encrypt_progress").and_then(Value::as_f64) {
                task.progress = progress.clamp(0.0, 100.0);
            }
            if let Some(done) = number("processed_bytes") {
                task.done_bytes = done;
            }
            if let Some(total) = number("total_bytes") {
                task.total_bytes = total;
            }
        }
        "decrypt_progress" => {
            task.status = "decrypting".into();
            if let Some(progress) = event.get("decrypt_progress").and_then(Value::as_f64) {
                task.progress = progress.clamp(0.0, 100.0);
            }
        }
        "scan_completed" => {
            if let Some(total) = number("total_size") {
                task.total_bytes = total;
            }
        }
        "skipped" => {
            if let Some(reason) = string("reason") {
                task.detail = reason.to_string();
            }
        }
        _ => return TaskEventEffect::NeedsReload,
    }
    TaskEventEffect::Updated
}

pub fn sort_tasks(tasks: &mut [TaskItem]) -> bool {
    fn rank(status: &str) -> u8 {
        match status {
            "downloading" | "uploading" | "transferring" | "running" | "scanning"
            | "encrypting" | "decrypting" | "pending" | "waiting" => 0,
            "paused" => 1,
            "completed" | "finished" => 2,
            "failed" | "error" => 3,
            _ => 4,
        }
    }

    let before: Vec<_> = tasks.iter().map(|task| task.id.clone()).collect();
    tasks.sort_by(|left, right| {
        rank(&left.status)
            .cmp(&rank(&right.status))
            .then_with(|| right.progress.total_cmp(&left.progress))
            .then_with(|| left.name.cmp(&right.name))
    });
    before
        .into_iter()
        .eq(tasks.iter().map(|task| task.id.clone()))
}

trait CheckedString {
    fn checked_into_string(self) -> Option<String>;
}

impl CheckedString for u64 {
    fn checked_into_string(self) -> Option<String> {
        (self > 0).then(|| self.to_string())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TaskKind {
    Download,
    Upload,
    Transfer,
    Folder,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ShareRecord {
    #[serde(rename = "shareId", default)]
    pub share_id: u64,
    #[serde(default)]
    pub shortlink: String,
    #[serde(default)]
    pub status: i32,
    #[serde(rename = "typicalPath", default)]
    pub typical_path: String,
    #[serde(rename = "expiredType", default)]
    pub expired_type: i32,
    #[serde(rename = "expiredTime", default)]
    pub expired_time: i64,
    #[serde(rename = "viewCount", default)]
    pub view_count: i32,
    #[serde(rename = "downloadCount", default)]
    pub download_count: i64,
    #[serde(rename = "transferCount", default)]
    pub transfer_count: i64,
}

impl ShareRecord {
    pub fn is_dead(&self) -> bool {
        self.status != 0 || self.expired_type == -1
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ShareListData {
    #[serde(default)]
    pub list: Vec<ShareRecord>,
    #[serde(default)]
    pub has_more: bool,
    #[serde(default)]
    pub page: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SettingsForm {
    pub download_threads: usize,
    pub download_chunk_mb: u64,
    pub download_concurrent: usize,
    pub upload_threads: usize,
    pub upload_chunk_mb: u64,
    pub upload_concurrent: usize,
    pub download_conflict: String,
    pub upload_conflict: String,
    pub share_temp_dir: String,
    pub proxy: String,
    pub proxy_host: String,
    pub proxy_port: u64,
    pub proxy_username: String,
    pub proxy_password: String,
    pub proxy_allow_fallback: bool,
    pub notify_enabled: bool,
    pub gotify_enabled: bool,
    pub gotify_server_url: String,
    pub gotify_app_token: String,
    pub gotify_priority: u64,
    pub webhook_enabled: bool,
    pub webhook_url: String,
    pub webhook_method: String,
    pub notify_download: bool,
    pub notify_upload: bool,
    pub notify_share_sync: bool,
    pub notify_autobackup: bool,
    pub exclude_preset_rules: Vec<String>,
    pub exclude_regex_preset_rules: Vec<String>,
    pub ui_remember_path: bool,
    pub ui_quick_bar: bool,
    pub ui_highlight_dead_shares: bool,
}

impl SettingsForm {
    pub fn from_config(value: &Value) -> Self {
        fn number(value: &Value, paths: &[&[&str]]) -> Option<u64> {
            paths.iter().find_map(|path| {
                let mut node = value;
                for key in *path {
                    node = node.get(*key)?;
                }
                node.as_u64().filter(|number| *number > 0)
            })
        }
        fn boolean(value: &Value, paths: &[&[&str]]) -> bool {
            paths
                .iter()
                .find_map(|path| {
                    let mut node = value;
                    for key in *path {
                        node = node.get(*key)?;
                    }
                    node.as_bool()
                })
                .unwrap_or(false)
        }
        fn string<'a>(value: &'a Value, paths: &[&[&str]]) -> Option<&'a str> {
            paths.iter().find_map(|path| {
                let mut node = value;
                for key in *path {
                    node = node.get(*key)?;
                }
                node.as_str().filter(|text| !text.is_empty())
            })
        }
        fn list(value: &Value, paths: &[&[&str]]) -> Vec<String> {
            paths
                .iter()
                .find_map(|path| {
                    let mut node = value;
                    for key in *path {
                        node = node.get(*key)?;
                    }
                    node.as_array().map(|items| {
                        items
                            .iter()
                            .filter_map(Value::as_str)
                            .map(str::to_string)
                            .collect()
                    })
                })
                .unwrap_or_default()
        }

        Self {
            download_threads: number(
                value,
                &[
                    &["download", "max_global_threads"],
                    &["download", "threads"],
                    &["download_threads"],
                ],
            )
            .unwrap_or(10) as usize,
            download_chunk_mb: number(
                value,
                &[
                    &["download", "chunk_size_mb"],
                    &["download", "chunk_mb"],
                    &["download_chunk_mb"],
                ],
            )
            .unwrap_or(4),
            download_concurrent: number(
                value,
                &[
                    &["download", "max_concurrent_tasks"],
                    &["download", "concurrent_tasks"],
                    &["download_concurrent"],
                ],
            )
            .unwrap_or(3) as usize,
            upload_threads: number(
                value,
                &[
                    &["upload", "max_global_threads"],
                    &["upload", "threads"],
                    &["upload_threads"],
                ],
            )
            .unwrap_or(10) as usize,
            upload_chunk_mb: number(
                value,
                &[
                    &["upload", "chunk_size_mb"],
                    &["upload", "chunk_mb"],
                    &["upload_chunk_mb"],
                ],
            )
            .unwrap_or(4),
            upload_concurrent: number(
                value,
                &[
                    &["upload", "max_concurrent_tasks"],
                    &["upload", "concurrent_tasks"],
                    &["upload_concurrent"],
                ],
            )
            .unwrap_or(5) as usize,
            download_conflict: string(
                value,
                &[
                    &["conflict_strategy", "default_download_strategy"],
                    &["default_download_strategy"],
                ],
            )
            .unwrap_or("overwrite")
            .to_string(),
            upload_conflict: string(
                value,
                &[
                    &["conflict_strategy", "default_upload_strategy"],
                    &["default_upload_strategy"],
                ],
            )
            .unwrap_or("smart_dedup")
            .to_string(),
            share_temp_dir: string(
                value,
                &[&["share_direct_download", "temp_dir"], &["share_temp_dir"]],
            )
            .unwrap_or("/.bpr_share_temp/")
            .to_string(),
            proxy: string(
                value,
                &[
                    &["network", "proxy", "proxy_type"],
                    &["proxy", "proxy_type"],
                ],
            )
            .unwrap_or("none")
            .to_string(),
            proxy_host: string(value, &[&["network", "proxy", "host"], &["proxy", "host"]])
                .unwrap_or_default()
                .to_string(),
            proxy_port: number(value, &[&["network", "proxy", "port"], &["proxy", "port"]])
                .unwrap_or(0),
            proxy_username: string(
                value,
                &[&["network", "proxy", "username"], &["proxy", "username"]],
            )
            .unwrap_or_default()
            .to_string(),
            proxy_password: string(
                value,
                &[&["network", "proxy", "password"], &["proxy", "password"]],
            )
            .unwrap_or_default()
            .to_string(),
            proxy_allow_fallback: value
                .pointer("/network/proxy/allow_fallback")
                .and_then(Value::as_bool)
                .unwrap_or(true),
            notify_enabled: boolean(
                value,
                &[&["notification", "enabled"], &["notifications", "enabled"]],
            ),
            gotify_enabled: boolean(value, &[&["notification", "gotify", "enabled"]]),
            gotify_server_url: string(value, &[&["notification", "gotify", "server_url"]])
                .unwrap_or_default()
                .to_string(),
            gotify_app_token: string(value, &[&["notification", "gotify", "app_token"]])
                .unwrap_or_default()
                .to_string(),
            gotify_priority: number(value, &[&["notification", "gotify", "priority"]]).unwrap_or(5),
            webhook_enabled: boolean(value, &[&["notification", "webhook", "enabled"]]),
            webhook_url: string(value, &[&["notification", "webhook", "url"]])
                .unwrap_or_default()
                .to_string(),
            webhook_method: string(value, &[&["notification", "webhook", "method"]])
                .unwrap_or("POST")
                .to_string(),
            notify_download: boolean(
                value,
                &[
                    &["notification", "events", "download_completed"],
                    &["notification", "events", "download"],
                ],
            ),
            notify_upload: boolean(
                value,
                &[
                    &["notification", "events", "upload_completed"],
                    &["notification", "events", "upload"],
                ],
            ),
            notify_share_sync: boolean(value, &[&["notification", "events", "share_sync"]]),
            notify_autobackup: boolean(value, &[&["notification", "events", "autobackup"]]),
            exclude_preset_rules: list(value, &[&["share_sync", "exclude_preset_rules"]]),
            exclude_regex_preset_rules: list(
                value,
                &[&["share_sync", "exclude_regex_preset_rules"]],
            ),
            ui_remember_path: value
                .pointer("/ui/remember_netdisk_path")
                .and_then(Value::as_bool)
                .unwrap_or(true),
            ui_quick_bar: value
                .pointer("/ui/account_quick_bar")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            ui_highlight_dead_shares: value
                .pointer("/ui/highlight_dead_shares")
                .and_then(Value::as_bool)
                .unwrap_or(true),
        }
    }
}

pub fn validate_remote_dir(path: &str) -> Result<(), String> {
    if path.trim().is_empty() {
        return Err("目标目录不能为空".into());
    }
    if !path.trim_start().starts_with('/') {
        return Err("目标目录必须以 / 开头".into());
    }
    if path.contains("..") {
        return Err("目标目录不能包含 ..".into());
    }
    Ok(())
}

pub fn validate_name(name: &str) -> Result<&str, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("名称不能为空".into());
    }
    if name.contains(['/', '\\']) {
        return Err("名称不能包含路径分隔符".into());
    }
    Ok(name)
}

pub fn validate_interval(text: &str) -> Result<u32, String> {
    let seconds = text
        .trim()
        .parse::<u32>()
        .map_err(|_| "轮询间隔必须是整数秒".to_string())?;
    if seconds < 600 {
        return Err("轮询间隔不能少于 600 秒".into());
    }
    Ok(seconds)
}

pub fn envelope_data(value: Value) -> Result<Value, String> {
    if let Some(code) = value.get("code").and_then(Value::as_i64) {
        if code != 0 {
            return Err(value
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("操作失败")
                .to_string());
        }
        return Ok(value.get("data").cloned().unwrap_or(Value::Null));
    }
    if let Some(success) = value.get("success").and_then(Value::as_bool) {
        if !success {
            return Err(value
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("操作失败")
                .to_string());
        }
        return Ok(value.get("data").cloned().unwrap_or(Value::Null));
    }
    if let Some(error) = value.get("error").and_then(Value::as_str) {
        return Err(error.to_string());
    }
    Ok(value)
}

pub fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 6] = ["B", "KB", "MB", "GB", "TB", "PB"];
    let mut value = bytes as f64;
    let mut index = 0;
    while value >= 1024.0 && index + 1 < UNITS.len() {
        value /= 1024.0;
        index += 1;
    }
    if index == 0 {
        format!("{bytes} B")
    } else if value >= 100.0 {
        format!("{value:.0} {}", UNITS[index])
    } else {
        format!("{value:.1} {}", UNITS[index])
    }
}

pub fn format_speed(bytes: u64) -> String {
    format!("{}/s", format_size(bytes))
}

pub fn format_eta(done: u64, total: u64, speed: u64) -> String {
    if speed == 0 || total <= done {
        return if total > 0 && done >= total {
            "已完成".into()
        } else {
            "--".into()
        };
    }
    let seconds = (total - done).div_ceil(speed);
    if seconds >= 3600 {
        format!("{} 小时 {} 分", seconds / 3600, seconds % 3600 / 60)
    } else if seconds >= 60 {
        format!("{} 分 {} 秒", seconds / 60, seconds % 60)
    } else {
        format!("{seconds} 秒")
    }
}

pub fn parent_path(path: &str) -> String {
    let trimmed = path.trim_end_matches('/');
    if trimmed.is_empty() {
        return "/".into();
    }
    match trimmed.rfind('/') {
        Some(0) | None => "/".into(),
        Some(index) => trimmed[..index].to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_sizes_and_eta() {
        assert_eq!(format_size(512), "512 B");
        assert_eq!(format_size(1536), "1.5 KB");
        assert_eq!(format_eta(50, 150, 50), "2 秒");
        assert_eq!(format_eta(150, 150, 50), "已完成");
    }

    #[test]
    fn parses_download_task_using_flexible_fields() {
        let value = serde_json::json!({
            "id": "abc",
            "local_path": "C:\\Downloads\\movie.mkv",
            "status": "downloading",
            "downloaded_size": 1024,
            "total_size": 2048,
            "speed": 512
        });
        let task = TaskItem::from_value(&value, TaskKind::Download).unwrap();
        assert_eq!(task.name, "movie.mkv");
        assert_eq!(task.progress, 50.0);
        assert_eq!(
            format_eta(task.done_bytes, task.total_bytes, task.speed),
            "2 秒"
        );
    }

    #[test]
    fn parses_api_envelopes_and_raw_payloads() {
        assert_eq!(
            envelope_data(serde_json::json!({"code":0,"data":{"x":1}})).unwrap(),
            serde_json::json!({"x":1})
        );
        assert_eq!(
            envelope_data(serde_json::json!({"code":401,"message":"登录已失效"})).unwrap_err(),
            "登录已失效"
        );
        assert_eq!(
            envelope_data(serde_json::json!({"accounts":[]})).unwrap(),
            serde_json::json!({"accounts":[]})
        );
        assert_eq!(
            envelope_data(serde_json::json!({"success":true,"data":{"x":1}})).unwrap(),
            serde_json::json!({"x":1})
        );
        assert_eq!(
            envelope_data(serde_json::json!({"success":false,"error":"失败"})).unwrap_err(),
            "失败"
        );
    }

    #[test]
    fn parent_path_handles_root_and_windows_style_remote_paths() {
        assert_eq!(parent_path("/a/b/c"), "/a/b");
        assert_eq!(parent_path("/a"), "/");
        assert_eq!(parent_path("/"), "/");
    }

    #[test]
    fn deserializes_primary_api_dtos() {
        let accounts: AccountsResponse = serde_json::from_value(serde_json::json!({
            "accounts": [{
                "uid": 7,
                "username": "demo",
                "nickname": "Demo",
                "vip_type": 2,
                "total_space": 100,
                "used_space": 25
            }],
            "active_uid": 7
        }))
        .unwrap();
        assert_eq!(accounts.active_uid, Some(7));
        assert_eq!(accounts.accounts[0].display_name(), "Demo");
        assert_eq!(accounts.accounts[0].vip_label(), "SVIP");

        let files: FileListData = serde_json::from_value(serde_json::json!({
            "list": [{
                "fs_id": 9,
                "path": "/a.txt",
                "server_filename": "a.enc",
                "size": 5,
                "isdir": 0,
                "original_name": "a.txt",
                "original_size": 3
            }],
            "dir": "/",
            "page": 1,
            "total": 1,
            "has_more": false
        }))
        .unwrap();
        assert_eq!(files.list[0].display_name(), "a.txt");
        assert_eq!(files.list[0].display_size(), 3);

        let status: QrStatus =
            serde_json::from_value(serde_json::json!({"status":"waiting"})).unwrap();
        assert!(matches!(status, QrStatus::Waiting));
        let shares: ShareListData = serde_json::from_value(serde_json::json!({
            "list": [{"shareId": 1, "shortlink": "abc", "status": 0}],
            "has_more": true,
            "page": 2
        }))
        .unwrap();
        assert!(shares.has_more);
    }

    #[test]
    fn handles_both_error_envelope_shapes() {
        assert_eq!(
            envelope_data(serde_json::json!({"success":false,"error":"boom"})).unwrap_err(),
            "boom"
        );
        assert_eq!(
            envelope_data(serde_json::json!({
                "code": 500,
                "message": "server error"
            }))
            .unwrap_err(),
            "server error"
        );
    }

    #[test]
    fn merges_progress_status_and_deletion_events() {
        let mut tasks = vec![TaskItem {
            id: "t1".into(),
            name: "file.bin".into(),
            status: "downloading".into(),
            total_bytes: 100,
            ..TaskItem::default()
        }];
        assert_eq!(
            apply_task_event(
                &mut tasks,
                TaskKind::Download,
                &serde_json::json!({
                    "event_type": "progress",
                    "task_id": "t1",
                    "downloaded_size": 40,
                    "total_size": 100,
                    "speed": 20,
                    "progress": 40.0
                })
            ),
            TaskEventEffect::Updated
        );
        assert_eq!(tasks[0].done_bytes, 40);
        assert_eq!(tasks[0].progress, 40.0);

        apply_task_event(
            &mut tasks,
            TaskKind::Download,
            &serde_json::json!({
                "event_type": "status_changed",
                "task_id": "t1",
                "new_status": "paused"
            }),
        );
        assert_eq!(tasks[0].status, "paused");

        apply_task_event(
            &mut tasks,
            TaskKind::Download,
            &serde_json::json!({
                "event_type": "completed",
                "task_id": "t1",
                "downloaded_size": 100,
                "total_size": 100
            }),
        );
        assert_eq!(tasks[0].progress, 100.0);
        assert_eq!(
            apply_task_event(
                &mut tasks,
                TaskKind::Download,
                &serde_json::json!({"event_type":"deleted","task_id":"t1"})
            ),
            TaskEventEffect::Removed
        );
        assert!(tasks.is_empty());
    }

    #[test]
    fn merges_created_events_and_keeps_active_tasks_first() {
        let mut tasks = vec![
            TaskItem {
                id: "done".into(),
                name: "done".into(),
                status: "completed".into(),
                progress: 100.0,
                ..TaskItem::default()
            },
            TaskItem {
                id: "paused".into(),
                name: "paused".into(),
                status: "paused".into(),
                progress: 30.0,
                ..TaskItem::default()
            },
        ];
        assert_eq!(
            apply_task_event(
                &mut tasks,
                TaskKind::Download,
                &serde_json::json!({
                    "event_type": "created",
                    "task_id": "running",
                    "remote_path": "/running.bin",
                    "local_path": "C:\\Downloads\\running.bin",
                    "total_size": 10
                })
            ),
            TaskEventEffect::Added
        );
        assert_eq!(tasks[0].id, "running");
        sort_tasks(&mut tasks);
        assert_eq!(
            tasks
                .iter()
                .map(|task| task.id.as_str())
                .collect::<Vec<_>>(),
            vec!["running", "paused", "done"]
        );
    }

    #[test]
    fn filters_accounts_and_selected_file_paths() {
        let accounts = vec![
            AccountSummary {
                uid: 1,
                username: "one".into(),
                ..AccountSummary::default()
            },
            AccountSummary {
                uid: 2,
                username: "two".into(),
                ..AccountSummary::default()
            },
        ];
        let others = other_accounts(&accounts, Some(1));
        assert_eq!(others.len(), 1);
        assert_eq!(others[0].uid, 2);

        let files = vec![
            FileItem {
                fs_id: 10,
                path: "/a".into(),
                server_filename: "a".into(),
                size: 1,
                isdir: 0,
                server_mtime: 0,
                is_encrypted: false,
                is_encrypted_folder: false,
                original_name: None,
                original_size: None,
            },
            FileItem {
                fs_id: 11,
                path: "/b".into(),
                server_filename: "b".into(),
                size: 1,
                isdir: 0,
                server_mtime: 0,
                is_encrypted: false,
                is_encrypted_folder: false,
                original_name: None,
                original_size: None,
            },
        ];
        let selected = HashSet::from([10]);
        assert_eq!(selected_file_paths(&files, &selected), vec!["/a"]);
    }

    #[test]
    fn validates_names_remote_paths_and_intervals() {
        assert_eq!(validate_name("  file.txt ").unwrap(), "file.txt");
        assert!(validate_name("a/b").is_err());
        assert!(validate_remote_dir("/docs").is_ok());
        assert!(validate_remote_dir("docs").is_err());
        assert!(validate_remote_dir("/a/../b").is_err());
        assert_eq!(validate_interval("1800").unwrap(), 1800);
        assert!(validate_interval("60").is_err());
        assert!(validate_interval("soon").is_err());
    }

    #[test]
    fn migrates_legacy_settings_and_supplies_defaults() {
        let migrated = SettingsForm::from_config(&serde_json::json!({
            "download_threads": 12,
            "download": {"chunk_mb": 8, "concurrent_tasks": 2},
            "upload": {"max_global_threads": 6},
            "share_temp_dir": "/tmp/share",
            "proxy": {"proxy_type": "http"},
            "notifications": {"enabled": true}
        }));
        assert_eq!(migrated.download_threads, 12);
        assert_eq!(migrated.download_chunk_mb, 8);
        assert_eq!(migrated.download_concurrent, 2);
        assert_eq!(migrated.upload_threads, 6);
        assert_eq!(migrated.upload_concurrent, 5);
        assert_eq!(migrated.share_temp_dir, "/tmp/share");
        assert_eq!(migrated.proxy, "http");
        assert!(migrated.notify_enabled);
        let detailed = SettingsForm::from_config(&serde_json::json!({
            "network": {
                "proxy": {
                    "proxy_type": "socks5",
                    "host": "127.0.0.1",
                    "port": 1080,
                    "username": "user",
                    "password": "secret",
                    "allow_fallback": false
                }
            },
            "notification": {
                "enabled": true,
                "gotify": {"enabled": true, "server_url": "https://gotify.local",
                            "app_token": "token", "priority": 8},
                "webhook": {"enabled": true, "url": "https://hook.local", "method": "PUT"},
                "events": {"download_completed": true, "upload_completed": true,
                            "share_sync": true, "autobackup": true}
            },
            "share_sync": {
                "exclude_preset_rules": ["*.tmp", "node_modules"],
                "exclude_regex_preset_rules": ["^~\\$"]
            },
            "ui": {
                "remember_netdisk_path": false,
                "account_quick_bar": true,
                "highlight_dead_shares": false
            }
        }));
        assert_eq!(detailed.proxy, "socks5");
        assert_eq!(detailed.proxy_host, "127.0.0.1");
        assert_eq!(detailed.proxy_port, 1080);
        assert_eq!(detailed.proxy_username, "user");
        assert_eq!(detailed.proxy_password, "secret");
        assert!(!detailed.proxy_allow_fallback);
        assert!(detailed.gotify_enabled);
        assert_eq!(detailed.gotify_server_url, "https://gotify.local");
        assert_eq!(detailed.gotify_app_token, "token");
        assert_eq!(detailed.gotify_priority, 8);
        assert!(detailed.webhook_enabled);
        assert_eq!(detailed.webhook_url, "https://hook.local");
        assert_eq!(detailed.webhook_method, "PUT");
        assert!(detailed.notify_download);
        assert!(detailed.notify_upload);
        assert!(detailed.notify_share_sync);
        assert!(detailed.notify_autobackup);
        assert_eq!(detailed.exclude_preset_rules, vec!["*.tmp", "node_modules"]);
        assert_eq!(detailed.exclude_regex_preset_rules, vec!["^~\\$"]);
        assert!(!detailed.ui_remember_path);
        assert!(detailed.ui_quick_bar);
        assert!(!detailed.ui_highlight_dead_shares);
    }
}
