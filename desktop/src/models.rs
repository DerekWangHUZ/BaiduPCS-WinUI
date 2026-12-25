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
        self.nickname
            .as_deref()
            .filter(|name| !name.is_empty())
            .unwrap_or(&self.username)
    }

    pub fn vip_label(&self) -> String {
        let base = match self.vip_type.unwrap_or(0) {
            2 => "SVIP",
            1 => "VIP",
            _ => "普通用户",
        };
        match self.vip_level {
            Some(level) if level > 0 && self.vip_type.unwrap_or(0) > 0 => {
                format!("{base} Lv.{level}")
            }
            _ => base.to_string(),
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
            .filter(|name| !name.is_empty())
            .unwrap_or(&self.server_filename)
    }

    pub fn display_size(&self) -> u64 {
        self.original_size.unwrap_or(self.size)
    }

    pub fn is_any_encrypted(&self) -> bool {
        self.is_encrypted || self.is_encrypted_folder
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
    pub local_path: String,
    pub remote_path: String,
    pub owner_uid: u64,
    pub group_id: Option<String>,
    pub is_backup: bool,
    pub is_folder: bool,
    pub is_encrypted: bool,
    pub is_rapid_upload: bool,
    pub is_share_direct_download: bool,
    pub auto_download: bool,
    pub transfer_task_id: Option<String>,
    pub download_task_ids: Vec<String>,
    pub total_files: u64,
    pub completed_files: u64,
    pub skipped_count: u64,
    pub skipped_size: u64,
    pub transferred_count: u64,
    pub total_count: u64,
    pub created_at: i64,
    pub completed_at: Option<i64>,
}

impl TaskItem {
    pub fn effective_kind(&self, page_kind: TaskKind) -> TaskKind {
        if self.is_folder && page_kind == TaskKind::Download {
            TaskKind::Folder
        } else {
            page_kind
        }
    }

    pub fn from_value(value: &Value, kind: TaskKind) -> Option<Self> {
        let object = value.as_object()?;
        let string = |keys: &[&str]| -> Option<String> {
            keys.iter().find_map(|key| {
                object
                    .get(*key)
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .map(ToOwned::to_owned)
            })
        };
        let u64_value = |keys: &[&str]| -> u64 {
            keys.iter()
                .find_map(|key| object.get(*key).and_then(Value::as_u64))
                .unwrap_or(0)
        };
        let i64_value = |keys: &[&str]| -> i64 {
            keys.iter()
                .find_map(|key| object.get(*key).and_then(Value::as_i64))
                .unwrap_or(0)
        };
        let f64_value = |keys: &[&str]| -> f64 {
            keys.iter()
                .find_map(|key| object.get(*key).and_then(Value::as_f64))
                .unwrap_or(0.0)
        };
        let bool_value = |keys: &[&str]| -> bool {
            keys.iter()
                .find_map(|key| object.get(*key).and_then(Value::as_bool))
                .unwrap_or(false)
        };

        let is_folder = kind == TaskKind::Folder
            || object.get("type").and_then(Value::as_str) == Some("folder")
            || object.contains_key("remote_root")
            || object.contains_key("folder_id");

        let effective_kind = if is_folder && kind == TaskKind::Download {
            TaskKind::Folder
        } else {
            kind
        };

        let id = string(&["id", "task_id", "folder_id"])
            .or_else(|| u64_value(&["shareId"]).checked_into_string())
            .unwrap_or_default();

        let local_path =
            string(&["local_path", "local_root", "local_download_path"]).unwrap_or_default();
        let remote_path = string(&["remote_path", "remote_root", "save_path"]).unwrap_or_default();

        let transfer_file_name =
            object
                .get("file_list")
                .and_then(Value::as_array)
                .and_then(|files| {
                    let first = files
                        .first()
                        .and_then(|item| item.get("name"))
                        .and_then(Value::as_str)?;
                    if files.len() > 1 {
                        Some(format!("{first} 等 {} 个文件", files.len()))
                    } else {
                        Some(first.to_string())
                    }
                });

        let name = match effective_kind {
            TaskKind::Download => string(&["original_filename", "file_name"]).or_else(|| {
                if !local_path.is_empty() {
                    Some(
                        local_path
                            .rsplit(['\\', '/'])
                            .next()
                            .unwrap_or(&local_path)
                            .to_string(),
                    )
                } else {
                    None
                }
            }),
            TaskKind::Upload => string(&["file_name"]).or_else(|| {
                if !local_path.is_empty() {
                    Some(
                        local_path
                            .rsplit(['\\', '/'])
                            .next()
                            .unwrap_or(&local_path)
                            .to_string(),
                    )
                } else {
                    None
                }
            }),
            TaskKind::Transfer => {
                transfer_file_name.or_else(|| string(&["file_name", "share_url"]))
            }
            TaskKind::Folder => string(&["original_name", "name"]).or_else(|| {
                string(&["remote_root"]).map(|path| {
                    path.trim_end_matches('/')
                        .rsplit('/')
                        .next()
                        .unwrap_or(&path)
                        .to_string()
                })
            }),
        }
        .or_else(|| string(&["path", "remote_path", "shortlink"]))
        .unwrap_or_else(|| id.clone());

        let done_bytes = u64_value(&["downloaded_size", "uploaded_size", "done_bytes"]);
        let total_bytes = u64_value(&["total_size", "total_bytes"]);
        let skipped_size = u64_value(&["skipped_size"]);
        let transferred_count = u64_value(&["transferred_count"]);
        let total_count = u64_value(&["total_count"]);

        let mut progress = if total_bytes > 0 {
            (done_bytes.saturating_add(skipped_size)) as f64 * 100.0 / total_bytes as f64
        } else {
            f64_value(&["progress", "decrypt_progress", "encrypt_progress"])
        };
        if total_count > 0 && effective_kind == TaskKind::Transfer {
            progress = transferred_count as f64 * 100.0 / total_count as f64;
        }

        let status = string(&["status"]).unwrap_or_else(|| "unknown".into());
        let error = string(&["error"]);
        let detail = error
            .clone()
            .or_else(|| {
                if !remote_path.is_empty() {
                    Some(remote_path.clone())
                } else {
                    string(&["share_url"])
                }
            })
            .or_else(|| (!local_path.is_empty()).then(|| local_path.clone()))
            .unwrap_or_default();

        let download_task_ids = object
            .get("download_task_ids")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .map(ToOwned::to_owned)
                    .collect()
            })
            .unwrap_or_default();

        Some(Self {
            id,
            name,
            status,
            progress: progress.clamp(0.0, 100.0),
            done_bytes,
            total_bytes,
            speed: u64_value(&["speed"]),
            error,
            detail,
            local_path,
            remote_path,
            owner_uid: u64_value(&["owner_uid", "uid"]),
            group_id: string(&["group_id"]),
            is_backup: bool_value(&["is_backup"]),
            is_folder,
            is_encrypted: bool_value(&["is_encrypted", "encrypt_enabled"]),
            is_rapid_upload: bool_value(&["is_rapid_upload"]),
            is_share_direct_download: bool_value(&["is_share_direct_download"]),
            auto_download: bool_value(&["auto_download"]),
            transfer_task_id: string(&["transfer_task_id"]),
            download_task_ids,
            total_files: u64_value(&["total_files"]),
            completed_files: u64_value(&["completed_files", "completed_count"]),
            skipped_count: u64_value(&["skipped_count"]),
            skipped_size,
            transferred_count,
            total_count,
            created_at: i64_value(&["created_at"]),
            completed_at: object.get("completed_at").and_then(Value::as_i64),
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
        // Folder child subtasks carry group_id and must not pollute the top-level downloads list.
        if kind == TaskKind::Download
            && event
                .get("group_id")
                .and_then(Value::as_str)
                .is_some_and(|group| !group.is_empty())
        {
            return TaskEventEffect::Ignored;
        }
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
            if let Some(completed_files) =
                number("completed_files").or_else(|| number("completed_count"))
            {
                task.completed_files = completed_files;
            }
            if let Some(total_files) = number("total_files") {
                task.total_files = total_files;
            }
            if let Some(progress) = event.get("progress").and_then(Value::as_f64) {
                task.progress = progress.clamp(0.0, 100.0);
            } else if task.total_bytes > 0 {
                task.progress = (task.done_bytes.saturating_add(task.skipped_size) as f64 * 100.0
                    / task.total_bytes as f64)
                    .clamp(0.0, 100.0);
            }
            if let Some(status) = string("status") {
                task.status = status.to_string();
            }
            if let (Some(done), Some(total)) = (number("transferred_count"), number("total_count"))
            {
                task.transferred_count = done;
                task.total_count = total;
                if total > 0 {
                    task.progress = (done as f64 * 100.0 / total as f64).clamp(0.0, 100.0);
                }
            }
        }
        "status_changed" => {
            if let Some(status) = string("new_status") {
                task.status = status.to_string();
                if matches!(status, "completed" | "finished" | "rapid_upload_success") {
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
        "paused" => {
            task.status = "paused".into();
            task.speed = 0;
        }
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
        "encrypt_completed" => {
            task.status = "uploading".into();
        }
        "decrypt_progress" => {
            task.status = "decrypting".into();
            if let Some(progress) = event.get("decrypt_progress").and_then(Value::as_f64) {
                task.progress = progress.clamp(0.0, 100.0);
            }
        }
        "decrypt_completed" => {
            task.status = "completed".into();
            task.progress = 100.0;
            task.speed = 0;
        }
        "scan_completed" => {
            if let Some(total) = number("total_size") {
                task.total_bytes = total;
            }
            if let Some(total_files) = number("total_files") {
                task.total_files = total_files;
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
    sort_tasks_by(tasks, "status", false)
}

pub fn sort_tasks_by(tasks: &mut [TaskItem], field: &str, desc: bool) -> bool {
    fn rank(status: &str) -> u8 {
        match status {
            "downloading" | "uploading" | "transferring" | "running" | "scanning"
            | "encrypting" | "decrypting" | "checking_rapid" | "checking_share" | "cleaning"
            | "queued" | "pending" | "waiting" => 0,
            "paused" => 1,
            "completed" | "finished" | "transferred" | "rapid_upload_success" => 2,
            "failed" | "error" | "transfer_failed" | "download_failed" => 3,
            _ => 4,
        }
    }

    let before: Vec<_> = tasks.iter().map(|task| task.id.clone()).collect();
    tasks.sort_by(|left, right| {
        let ord = match field {
            "created_at" => right.created_at.cmp(&left.created_at),
            "name" => left.name.to_lowercase().cmp(&right.name.to_lowercase()),
            "size" => left.total_bytes.cmp(&right.total_bytes),
            "progress" => left.progress.total_cmp(&right.progress),
            "speed" => left.speed.cmp(&right.speed),
            _ => rank(&left.status)
                .cmp(&rank(&right.status))
                .then_with(|| right.progress.total_cmp(&left.progress))
                .then_with(|| left.name.cmp(&right.name)),
        };
        if desc {
            ord.reverse()
        } else {
            ord
        }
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
    pub download_count: Option<i64>,
    #[serde(rename = "transferCount", default)]
    pub transfer_count: Option<i64>,
}

impl ShareRecord {
    pub fn dead_kind(&self, now: i64) -> Option<&'static str> {
        // status == 3 表示审核中，不是失效
        if self.status == 1 {
            return Some("deleted");
        }
        if self.expired_type == -1
            || (self.expired_type == 0 && self.expired_time > 0 && self.expired_time < now)
        {
            return Some("expired");
        }
        if self.status != 0 && self.status != 3 {
            return Some("invalid");
        }
        None
    }

    pub fn is_dead(&self) -> bool {
        let now = chrono::Utc::now().timestamp();
        self.dead_kind(now).is_some()
    }

    pub fn status_label(&self) -> &'static str {
        let now = chrono::Utc::now().timestamp();
        match self.dead_kind(now) {
            Some("deleted") => "已删除",
            Some("expired") => "已过期",
            Some(_) => "已失效",
            None if self.status == 3 => "审核中",
            None => "正常",
        }
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
#[allow(dead_code)]
pub struct ShareListData {
    #[serde(default)]
    pub list: Vec<ShareRecord>,
    #[serde(default)]
    pub total: u32,
    #[serde(default)]
    pub count: usize,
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
    pub download_max_retries: u32,
    pub download_ask_each_time: bool,
    pub default_download_account_uid: Option<u64>,
    pub upload_threads: usize,
    pub upload_chunk_mb: u64,
    pub upload_concurrent: usize,
    pub upload_max_retries: u32,
    pub upload_skip_hidden_files: bool,
    pub upload_skip_rapid_upload: bool,
    pub download_conflict: String,
    pub upload_conflict: String,
    pub transfer_default_behavior: String,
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
    pub webhook_content_type: String,
    pub webhook_body_template: String,
    pub webhook_timeout_secs: u64,
    pub webhook_headers_text: String,
    pub notify_download: bool,
    pub notify_download_failed: bool,
    pub notify_transfer: bool,
    pub notify_transfer_failed: bool,
    pub notify_share_sync: bool,
    pub notify_share_sync_failed: bool,
    pub notify_share_sync_link_invalid: bool,
    pub notify_autobackup: bool,
    pub notify_autobackup_failed: bool,
    pub notify_share_sync_file_list_limit: u32,
    pub exclude_preset_rules: Vec<String>,
    pub exclude_regex_preset_rules: Vec<String>,
    pub ui_remember_path: bool,
    pub ui_quick_bar: bool,
    pub ui_highlight_dead_shares: bool,
    pub ui_disable_dead_share_actions: bool,
}

impl SettingsForm {
    pub fn from_config(value: &Value) -> Self {
        fn number(value: &Value, paths: &[&[&str]]) -> Option<u64> {
            paths.iter().find_map(|path| {
                let mut node = value;
                for key in *path {
                    node = node.get(*key)?;
                }
                node.as_u64()
            })
        }
        fn boolean_or(value: &Value, paths: &[&[&str]], default: bool) -> bool {
            paths
                .iter()
                .find_map(|path| {
                    let mut node = value;
                    for key in *path {
                        node = node.get(*key)?;
                    }
                    node.as_bool()
                })
                .unwrap_or(default)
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

        let headers_text = value
            .pointer("/notification/webhook/headers")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| {
                        let name = item.get("name").and_then(Value::as_str)?.trim();
                        if name.is_empty() {
                            return None;
                        }
                        let val = item
                            .get("value")
                            .and_then(Value::as_str)
                            .unwrap_or_default();
                        Some(format!("{name}: {val}"))
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .unwrap_or_default();

        let raw_dl_conflict = string(
            value,
            &[
                &["conflict_strategy", "default_download_strategy"],
                &["default_download_strategy"],
            ],
        )
        .unwrap_or("overwrite");
        let download_conflict = match raw_dl_conflict {
            "skip" => "skip",
            "auto_rename" | "versioned" => "auto_rename",
            _ => "overwrite",
        }
        .to_string();

        let raw_up_conflict = string(
            value,
            &[
                &["conflict_strategy", "default_upload_strategy"],
                &["default_upload_strategy"],
            ],
        )
        .unwrap_or("smart_dedup");
        let upload_conflict = match raw_up_conflict {
            "overwrite" => "overwrite",
            "auto_rename" | "versioned" => "auto_rename",
            _ => "smart_dedup",
        }
        .to_string();

        Self {
            download_threads: number(
                value,
                &[
                    &["download", "max_global_threads"],
                    &["download", "threads"],
                    &["download_threads"],
                ],
            )
            .filter(|n| *n > 0)
            .unwrap_or(10) as usize,
            download_chunk_mb: number(
                value,
                &[
                    &["download", "chunk_size_mb"],
                    &["download", "chunk_mb"],
                    &["download_chunk_mb"],
                ],
            )
            .filter(|n| *n > 0)
            .unwrap_or(4),
            download_concurrent: number(
                value,
                &[
                    &["download", "max_concurrent_tasks"],
                    &["download", "concurrent_tasks"],
                    &["download_concurrent"],
                ],
            )
            .filter(|n| *n > 0)
            .unwrap_or(3) as usize,
            download_max_retries: number(value, &[&["download", "max_retries"]]).unwrap_or(3)
                as u32,
            download_ask_each_time: boolean_or(value, &[&["download", "ask_each_time"]], false),
            default_download_account_uid: value
                .pointer("/download/default_download_account_uid")
                .and_then(Value::as_u64),
            upload_threads: number(
                value,
                &[
                    &["upload", "max_global_threads"],
                    &["upload", "threads"],
                    &["upload_threads"],
                ],
            )
            .filter(|n| *n > 0)
            .unwrap_or(10) as usize,
            upload_chunk_mb: number(
                value,
                &[
                    &["upload", "chunk_size_mb"],
                    &["upload", "chunk_mb"],
                    &["upload_chunk_mb"],
                ],
            )
            .filter(|n| *n > 0)
            .unwrap_or(4),
            upload_concurrent: number(
                value,
                &[
                    &["upload", "max_concurrent_tasks"],
                    &["upload", "concurrent_tasks"],
                    &["upload_concurrent"],
                ],
            )
            .filter(|n| *n > 0)
            .unwrap_or(5) as usize,
            upload_max_retries: number(value, &[&["upload", "max_retries"]]).unwrap_or(3) as u32,
            upload_skip_hidden_files: boolean_or(value, &[&["upload", "skip_hidden_files"]], true),
            upload_skip_rapid_upload: boolean_or(value, &[&["upload", "skip_rapid_upload"]], false),
            download_conflict,
            upload_conflict,
            transfer_default_behavior: string(value, &[&["transfer", "default_behavior"]])
                .unwrap_or("transfer_only")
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
            proxy_allow_fallback: boolean_or(
                value,
                &[&["network", "proxy", "allow_fallback"]],
                true,
            ),
            notify_enabled: boolean_or(
                value,
                &[&["notification", "enabled"], &["notifications", "enabled"]],
                false,
            ),
            gotify_enabled: boolean_or(value, &[&["notification", "gotify", "enabled"]], false),
            gotify_server_url: string(value, &[&["notification", "gotify", "server_url"]])
                .unwrap_or_default()
                .to_string(),
            gotify_app_token: string(value, &[&["notification", "gotify", "app_token"]])
                .unwrap_or_default()
                .to_string(),
            gotify_priority: number(value, &[&["notification", "gotify", "priority"]]).unwrap_or(5),
            webhook_enabled: boolean_or(value, &[&["notification", "webhook", "enabled"]], false),
            webhook_url: string(value, &[&["notification", "webhook", "url"]])
                .unwrap_or_default()
                .to_string(),
            webhook_method: string(value, &[&["notification", "webhook", "method"]])
                .unwrap_or("POST")
                .to_string(),
            webhook_content_type: string(value, &[&["notification", "webhook", "content_type"]])
                .unwrap_or("application/json")
                .to_string(),
            webhook_body_template: string(value, &[&["notification", "webhook", "body_template"]])
                .unwrap_or_default()
                .to_string(),
            webhook_timeout_secs: number(value, &[&["notification", "webhook", "timeout_secs"]])
                .filter(|n| *n > 0)
                .unwrap_or(10),
            webhook_headers_text: headers_text,
            notify_download: boolean_or(
                value,
                &[
                    &["notification", "events", "download_completed"],
                    &["notification", "events", "download"],
                ],
                true,
            ),
            notify_download_failed: boolean_or(
                value,
                &[&["notification", "events", "download_failed"]],
                true,
            ),
            notify_transfer: boolean_or(
                value,
                &[
                    &["notification", "events", "transfer_completed"],
                    &["notification", "events", "upload_completed"],
                    &["notification", "events", "upload"],
                ],
                true,
            ),
            notify_transfer_failed: boolean_or(
                value,
                &[&["notification", "events", "transfer_failed"]],
                true,
            ),
            notify_share_sync: boolean_or(
                value,
                &[
                    &["notification", "events", "share_sync_updated"],
                    &["notification", "events", "share_sync"],
                ],
                true,
            ),
            notify_share_sync_failed: boolean_or(
                value,
                &[&["notification", "events", "share_sync_failed"]],
                true,
            ),
            notify_share_sync_link_invalid: boolean_or(
                value,
                &[&["notification", "events", "share_sync_link_invalid"]],
                true,
            ),
            notify_autobackup: boolean_or(
                value,
                &[
                    &["notification", "events", "backup_completed"],
                    &["notification", "events", "autobackup"],
                ],
                true,
            ),
            notify_autobackup_failed: boolean_or(
                value,
                &[&["notification", "events", "backup_failed"]],
                true,
            ),
            notify_share_sync_file_list_limit: number(
                value,
                &[&["notification", "share_sync_file_list_limit"]],
            )
            .unwrap_or(5)
            .min(50) as u32,
            exclude_preset_rules: list(value, &[&["share_sync", "exclude_preset_rules"]]),
            exclude_regex_preset_rules: list(
                value,
                &[&["share_sync", "exclude_regex_preset_rules"]],
            ),
            ui_remember_path: boolean_or(value, &[&["ui", "remember_netdisk_path"]], true),
            ui_quick_bar: boolean_or(value, &[&["ui", "account_quick_bar"]], false),
            ui_highlight_dead_shares: boolean_or(value, &[&["ui", "highlight_dead_shares"]], true),
            ui_disable_dead_share_actions: boolean_or(
                value,
                &[&["ui", "disable_dead_share_actions"]],
                false,
            ),
        }
    }

    pub fn parse_webhook_headers(&self) -> Vec<Value> {
        self.webhook_headers_text
            .lines()
            .filter_map(|line| {
                let (name, val) = line.split_once(':')?;
                let name = name.trim();
                if name.is_empty() {
                    return None;
                }
                Some(serde_json::json!({
                    "name": name,
                    "value": val.trim()
                }))
            })
            .collect()
    }

    pub fn notification_json(&self) -> Value {
        let mut webhook = serde_json::json!({
            "enabled": self.webhook_enabled,
            "url": self.webhook_url.trim(),
            "method": self.webhook_method.trim(),
            "headers": self.parse_webhook_headers(),
            "content_type": if self.webhook_content_type.trim().is_empty() {
                "application/json"
            } else {
                self.webhook_content_type.trim()
            },
            "timeout_secs": self.webhook_timeout_secs.clamp(1, 60),
        });
        if !self.webhook_body_template.trim().is_empty() {
            webhook["body_template"] = Value::String(self.webhook_body_template.clone());
        }
        serde_json::json!({
            "enabled": self.notify_enabled,
            "gotify": {
                "enabled": self.gotify_enabled,
                "server_url": self.gotify_server_url.trim(),
                "app_token": self.gotify_app_token.trim(),
                "priority": self.gotify_priority.min(10),
            },
            "webhook": webhook,
            "events": {
                "share_sync_updated": self.notify_share_sync,
                "share_sync_failed": self.notify_share_sync_failed,
                "share_sync_link_invalid": self.notify_share_sync_link_invalid,
                "transfer_completed": self.notify_transfer,
                "transfer_failed": self.notify_transfer_failed,
                "download_completed": self.notify_download,
                "download_failed": self.notify_download_failed,
                "backup_completed": self.notify_autobackup,
                "backup_failed": self.notify_autobackup_failed,
            },
            "share_sync_file_list_limit": self.notify_share_sync_file_list_limit.min(50),
        })
    }

    pub fn proxy_json(&self) -> Value {
        serde_json::json!({
            "proxy_type": self.proxy,
            "host": self.proxy_host.trim(),
            "port": self.proxy_port,
            "username": if self.proxy_username.trim().is_empty() {
                Value::Null
            } else {
                Value::String(self.proxy_username.trim().to_string())
            },
            "password": if self.proxy_password.is_empty() {
                Value::Null
            } else {
                Value::String(self.proxy_password.clone())
            },
            "allow_fallback": self.proxy_allow_fallback,
        })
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
    if name.contains(['/', '\\', '<', '>', ':', '"', '|', '?', '*']) {
        return Err("名称不能包含 / \\ < > : \" | ? * 等非法字符".into());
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

/// Extract a 4-character alphanumeric extraction code from pasted Baidu share text.
pub fn extract_share_password(text: &str) -> Option<String> {
    for marker in ["提取码：", "提取码:", "pwd=", "PWD="] {
        if let Some(pos) = text.find(marker) {
            let rest = text[pos + marker.len()..].trim_start();
            let code: String = rest
                .chars()
                .take(4)
                .take_while(char::is_ascii_alphanumeric)
                .collect();
            if code.len() == 4 {
                return Some(code);
            }
        }
    }
    None
}

/// Split multi-line rule input strictly by newline so commas (e.g. regex `{1,3}` or filenames)
/// and trailing spaces in paths are preserved.
pub fn split_lines(text: &str) -> Vec<String> {
    text.lines()
        .map(|line| line.trim_end_matches('\r'))
        .filter(|line| !line.trim().is_empty())
        .map(str::to_string)
        .collect()
}

pub fn envelope_with_message(value: Value) -> Result<(Value, Option<String>), String> {
    if let Some(code) = value.get("code").and_then(Value::as_i64) {
        if code != 0 {
            return Err(value
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("操作失败")
                .to_string());
        }
        let message = value
            .get("message")
            .and_then(Value::as_str)
            .filter(|m| !m.is_empty() && !m.eq_ignore_ascii_case("success"))
            .map(ToOwned::to_owned);
        return Ok((value.get("data").cloned().unwrap_or(Value::Null), message));
    }
    if let Some(success) = value.get("success").and_then(Value::as_bool) {
        if !success {
            return Err(value
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("操作失败")
                .to_string());
        }
        let message = value
            .get("message")
            .and_then(Value::as_str)
            .filter(|m| !m.is_empty())
            .map(ToOwned::to_owned);
        return Ok((value.get("data").cloned().unwrap_or(Value::Null), message));
    }
    if let Some(error) = value.get("error").and_then(Value::as_str) {
        return Err(error.to_string());
    }
    Ok((value, None))
}

pub fn envelope_data(value: Value) -> Result<Value, String> {
    envelope_with_message(value).map(|(data, _)| data)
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

pub fn format_iso_time(raw: &str) -> String {
    if raw.trim().is_empty() {
        return "—".into();
    }
    chrono::DateTime::parse_from_rfc3339(raw)
        .map(|time| {
            time.with_timezone(&chrono::Local)
                .format("%Y-%m-%d %H:%M")
                .to_string()
        })
        .unwrap_or_else(|_| raw.to_string())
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
    fn parses_download_and_folder_tasks() {
        let value = serde_json::json!({
            "type": "file",
            "id": "abc",
            "local_path": "C:\\Downloads\\movie.mkv",
            "remote_path": "/movie.mkv",
            "status": "downloading",
            "downloaded_size": 1024,
            "total_size": 2048,
            "speed": 512
        });
        let task = TaskItem::from_value(&value, TaskKind::Download).unwrap();
        assert_eq!(task.name, "movie.mkv");
        assert!(!task.is_folder);
        assert_eq!(task.progress, 50.0);
        assert_eq!(
            format_eta(task.done_bytes, task.total_bytes, task.speed),
            "2 秒"
        );

        let folder_val = serde_json::json!({
            "type": "folder",
            "id": "fld-1",
            "name": "相册",
            "remote_root": "/相册",
            "status": "downloading",
            "completed_files": 2,
            "total_files": 5
        });
        let folder = TaskItem::from_value(&folder_val, TaskKind::Download).unwrap();
        assert!(folder.is_folder);
        assert_eq!(folder.effective_kind(TaskKind::Download), TaskKind::Folder);
        assert_eq!(folder.completed_files, 2);
        assert_eq!(folder.total_files, 5);
    }

    #[test]
    fn extracts_password_and_preserves_commas_in_lines() {
        assert_eq!(
            extract_share_password("链接: https://pan.baidu.com/s/1abc 提取码：a1B2"),
            Some("a1B2".into())
        );
        assert_eq!(
            extract_share_password("https://pan.baidu.com/s/1abc?pwd=xy9z"),
            Some("xy9z".into())
        );
        assert_eq!(
            split_lines("^/a/{1,3}.txt\n*.tmp\n"),
            vec!["^/a/{1,3}.txt", "*.tmp"]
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
        let (_, msg) = envelope_with_message(serde_json::json!({
            "code": 0,
            "message": "缺少 PTOKEN，部分功能可能受限",
            "data": {"uid": 1}
        }))
        .unwrap();
        assert_eq!(msg.as_deref(), Some("缺少 PTOKEN，部分功能可能受限"));
    }

    #[test]
    fn validates_names_remote_paths_and_intervals() {
        assert_eq!(validate_name("  file.txt ").unwrap(), "file.txt");
        assert!(validate_name("a/b").is_err());
        assert!(validate_name("a:b").is_err());
        assert!(validate_name("a*b").is_err());
        assert!(validate_remote_dir("/docs").is_ok());
        assert!(validate_remote_dir("docs").is_err());
        assert!(validate_remote_dir("/a/../b").is_err());
        assert_eq!(validate_interval("1800").unwrap(), 1800);
        assert!(validate_interval("60").is_err());
    }

    #[test]
    fn reads_and_roundtrips_notification_and_conflict_settings() {
        let form = SettingsForm::from_config(&serde_json::json!({
            "conflict_strategy": {
                "default_download_strategy": "auto_rename",
                "default_upload_strategy": "auto_rename"
            },
            "notification": {
                "enabled": true,
                "gotify": {"enabled": true, "server_url": "https://gotify.local", "app_token": "tok", "priority": 8},
                "webhook": {"enabled": true, "url": "https://hook.local", "method": "PUT", "timeout_secs": 20},
                "events": {
                    "download_completed": true,
                    "download_failed": false,
                    "transfer_completed": true,
                    "transfer_failed": true,
                    "share_sync_updated": true,
                    "share_sync_failed": false,
                    "share_sync_link_invalid": true,
                    "backup_completed": true,
                    "backup_failed": false
                },
                "share_sync_file_list_limit": 12
            },
            "ui": {
                "remember_netdisk_path": false,
                "account_quick_bar": true,
                "highlight_dead_shares": false,
                "disable_dead_share_actions": true
            }
        }));
        assert_eq!(form.download_conflict, "auto_rename");
        assert_eq!(form.upload_conflict, "auto_rename");
        assert!(form.notify_transfer);
        assert!(form.notify_share_sync);
        assert!(form.notify_autobackup);
        assert!(!form.notify_download_failed);
        assert_eq!(form.notify_share_sync_file_list_limit, 12);
        assert!(form.ui_disable_dead_share_actions);
    }

    #[test]
    fn recomputes_progress_and_skips_folder_subtasks_on_ws_events() {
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
                    "speed": 20
                })
            ),
            TaskEventEffect::Updated
        );
        assert_eq!(tasks[0].progress, 40.0);

        // Folder subtask with group_id must be ignored in top-level downloads
        assert_eq!(
            apply_task_event(
                &mut tasks,
                TaskKind::Download,
                &serde_json::json!({
                    "event_type": "created",
                    "task_id": "sub-1",
                    "group_id": "folder-1"
                })
            ),
            TaskEventEffect::Ignored
        );
        assert_eq!(tasks.len(), 1);
    }
}
