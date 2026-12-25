use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::Context as _;
use serde_json::{json, Value};
use windows_reactor::*;

use crate::backend::{BackendClient, Method, SidecarState};
use crate::models::{
    apply_task_event, envelope_data, envelope_with_message, extract_share_password, other_accounts,
    selected_file_paths, split_lines, AccountSummary, AccountsResponse, FileItem, FileListData,
    LocalEntry, LocalListData, PublicUserInfo, QrCode, QrStatus, ShareListData, ShareRecord,
    TaskEventEffect, TaskItem, TaskKind, TasksSummary,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Files,
    Local,
    Downloads,
    Uploads,
    Transfers,
    ShareSync,
    AutoBackup,
    CloudDl,
    Shares,
    Settings,
    Login,
}

impl Page {
    pub const ALL: [Self; 10] = [
        Self::Files,
        Self::Local,
        Self::Downloads,
        Self::Uploads,
        Self::Transfers,
        Self::ShareSync,
        Self::AutoBackup,
        Self::CloudDl,
        Self::Shares,
        Self::Settings,
    ];

    pub fn tag(self) -> &'static str {
        match self {
            Self::Files => "files",
            Self::Local => "local",
            Self::Downloads => "downloads",
            Self::Uploads => "uploads",
            Self::Transfers => "transfers",
            Self::ShareSync => "share-sync",
            Self::AutoBackup => "autobackup",
            Self::CloudDl => "cloud-dl",
            Self::Shares => "shares",
            Self::Settings => "settings",
            Self::Login => "login",
        }
    }

    pub fn from_tag(tag: &str) -> Self {
        match tag {
            "local" => Self::Local,
            "downloads" => Self::Downloads,
            "uploads" => Self::Uploads,
            "transfers" => Self::Transfers,
            "share-sync" => Self::ShareSync,
            "autobackup" => Self::AutoBackup,
            "cloud-dl" => Self::CloudDl,
            "shares" => Self::Shares,
            "settings" => Self::Settings,
            "login" => Self::Login,
            _ => Self::Files,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Files => "网盘管理",
            Self::Local => "本地文件",
            Self::Downloads => "下载管理",
            Self::Uploads => "上传管理",
            Self::Transfers => "转存管理",
            Self::ShareSync => "分享同步",
            Self::AutoBackup => "自动备份",
            Self::CloudDl => "离线下载",
            Self::Shares => "分享管理",
            Self::Settings => "系统设置",
            Self::Login => "添加账号",
        }
    }

    pub fn icon(self) -> Symbol {
        match self {
            Self::Files => Symbol::Folder,
            Self::Local => Symbol::OpenLocal,
            Self::Downloads => Symbol::Download,
            Self::Uploads => Symbol::Upload,
            Self::Transfers => Symbol::Sync,
            Self::ShareSync => Symbol::Link,
            Self::AutoBackup => Symbol::Save,
            Self::CloudDl => Symbol::Globe,
            Self::Shares => Symbol::People,
            Self::Settings => Symbol::Setting,
            Self::Login => Symbol::Account,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskFilter {
    All,
    Active,
    Waiting,
    Completed,
    Failed,
}

#[derive(Clone, Debug)]
#[allow(clippy::enum_variant_names)]
pub enum Action {
    Navigate(Page),
    Refresh,
    RefreshSummary,
    ShowLogin,
    ShowProfile,
    Logout,
    StartQr,
    PollQr,
    CookieLogin,
    AddAccountCookie,
    SwitchAccount(u64),
    DeleteAccount(u64),
    FileOpen(usize),
    FilePreviewRow(usize),
    FileDir(String),
    FileUp,
    FileSearch,
    FileClearSearch,
    FileSort(String),
    FileToggle(usize),
    FileToggleSelectAll,
    FileLoadMore,
    FileNewFolder,
    FileRename,
    FileRenameRow(usize),
    FileDownload,
    FileDownloadRow(usize),
    FileShare,
    FileShareRow(usize),
    FileDelete,
    FileDeleteRow(usize),
    FileCopy,
    FileCopyRow(usize),
    FileMove,
    FileMoveRow(usize),
    FileCrossCopy,
    FileCrossCopyRow(usize),
    FileCrossMove,
    FileCrossMoveRow(usize),
    FileCrossDownload,
    FileCrossDownloadRow(usize),
    FileUpload,
    FileUploadOptions,
    FileUploadFolder,
    LocalOpen(usize),
    LocalPreview(usize),
    LocalUp,
    LocalToggle(usize),
    LocalToggleSelectAll,
    LocalSort(String),
    LocalLoadMore,
    LocalDelete,
    LocalUploadSelected,
    TaskFilterChanged(TaskFilter),
    TaskSort(String),
    TaskDetail(TaskKind, String),
    TaskScanCancel(TaskKind, String),
    TaskSkipped(TaskKind, String),
    TaskOpenFolder,
    TaskOpenLocal(TaskKind, String),
    TaskOpenRemote(TaskKind, String),
    TaskPause(TaskKind, String),
    TaskResume(TaskKind, String),
    TaskDelete(TaskKind, String),
    TaskCancelTransfer(String),
    TaskClearFailed(TaskKind),
    TaskClearCompleted(TaskKind),
    TaskBatchPause(TaskKind),
    TaskBatchResume(TaskKind),
    TransferAdd,
    ShareDirectAdd,
    SubscriptionAdd,
    SubscriptionEdit(String),
    SubscriptionRuns(String),
    SubscriptionRunItems(String),
    SubscriptionToggle(String, bool),
    SubscriptionTrigger(String),
    SubscriptionResume(String),
    SubscriptionDelete(String),
    SubscriptionCancelScan(String),
    BackupAdd,
    BackupEdit(String),
    BackupToggle(String, bool),
    BackupTrigger(String),
    BackupDelete(String),
    BackupShowTasks(String),
    BackupShowFiles(String),
    BackupRetryFile(String, String),
    BackupResetSync(String),
    BackupCleanup,
    BackupTaskAction(String, String),
    CloudAdd,
    CloudRefresh,
    CloudDetail(String),
    CloudCancel(String),
    CloudDelete(String),
    ShareCopy(usize),
    ShareCopyPassword(usize),
    ShareDetail(u64),
    ShareCancelOne(u64),
    ShareToggle(usize),
    ShareToggleSelectAll,
    ShareCancelSelected,
    ShareExpire,
    SharePage(i32),
    SettingsSave,
    SettingsResetRecommended,
    SettingsCleanupTempDirs,
    SettingsPickDownloadDir,
    SettingsTestProxy,
    SettingsTestNotify,
    EncryptionRefresh,
    EncryptionGenerate,
    EncryptionImport,
    EncryptionExport,
    EncryptionExportBundle,
    EncryptionExportMapping,
    EncryptionExportKeys,
    EncryptionDelete,
    DialogSubmit,
    DialogClose,
    DismissNotice,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Cookie,
    FileSearch,
    SubscriptionRunFilter,
    Dialog1,
    Dialog2,
    Dialog3,
    Dialog4,
    Dialog5,
    Dialog6,
    Dialog7,
    Dialog8,
    DownloadTarget,
    DialogChoice2,
    DialogChoice3,
    DialogChoice4,
    DialogBool2,
    Setting(SettingField),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingField {
    DownloadThreads,
    DownloadChunk,
    DownloadConcurrent,
    DownloadMaxRetries,
    DownloadAskEachTime,
    UploadThreads,
    UploadChunk,
    UploadConcurrent,
    UploadMaxRetries,
    UploadSkipHidden,
    UploadSkipRapid,
    DownloadConflict,
    UploadConflict,
    TransferDefaultBehavior,
    ShareTempDir,
    ProxyType,
    ProxyHost,
    ProxyPort,
    ProxyUsername,
    ProxyPassword,
    ProxyFallback,
    NotifyEnabled,
    GotifyEnabled,
    GotifyServer,
    GotifyToken,
    GotifyPriority,
    WebhookEnabled,
    WebhookUrl,
    WebhookMethod,
    WebhookContentType,
    WebhookBodyTemplate,
    WebhookTimeout,
    WebhookHeaders,
    NotifyDownload,
    NotifyDownloadFailed,
    NotifyTransfer,
    NotifyTransferFailed,
    NotifyShareSync,
    NotifyShareSyncFailed,
    NotifyShareSyncLinkInvalid,
    NotifyAutobackup,
    NotifyAutobackupFailed,
    NotifyFileListLimit,
    ExcludePresets,
    ExcludeRegexPresets,
    UiRememberPath,
    UiQuickBar,
    UiHighlightDead,
    UiDisableDeadShareActions,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DialogKind {
    NewFolder,
    Rename,
    Copy,
    Move,
    CrossCopy,
    CrossMove,
    CrossDownload,
    Share,
    ShareExpire,
    ShareResult,
    UserProfile,
    FilePreview,
    Transfer,
    ShareDirectDownload,
    NewSubscription,
    EditSubscription,
    NewBackup,
    EditBackup,
    UploadOptions,
    CloudDownload,
    ImportKey,
    ConfirmDeleteFiles,
    ConfirmDeleteLocalFiles,
    ConfirmDeleteAccount(u64),
    ConfirmCancelShares,
    ConfirmDeleteTask(TaskKind, String),
    ConfirmCancelTransfer(String),
    ConfirmCancelCloud(String),
    ConfirmClearFailed(TaskKind),
    ConfirmClearCompleted(TaskKind),
    ConfirmDeleteSubscription(String),
    ConfirmDeleteBackup(String),
    ConfirmResetBackupSync(String),
    ConfirmBackupCleanup,
    ConfirmDeleteCloud(u64),
    ConfirmDeleteKey,
    ConfirmResetRecommended,
    ConfirmCleanupTempDirs,
    ConfirmLogout,
}

#[derive(Clone, Debug)]
pub struct DialogState {
    pub kind: DialogKind,
    pub id: String,
    pub title: String,
    pub primary: String,
    pub secondary: String,
    pub text1: String,
    pub text2: String,
    pub text3: String,
    pub text4: String,
    pub text5: String,
    pub text6: String,
    pub text7: String,
    pub text8: String,
    pub choice: usize,
    pub choice2: usize,
    pub choice3: usize,
    pub choice4: usize,
    pub choices2: Vec<String>,
    pub choices3: Vec<String>,
    pub choices4: Vec<String>,
    pub checked: bool,
    pub checked2: bool,
    pub choices: Vec<String>,
}

impl DialogState {
    pub fn new(kind: DialogKind, title: impl Into<String>) -> Self {
        Self {
            kind,
            id: String::new(),
            title: title.into(),
            primary: "确定".into(),
            secondary: String::new(),
            text1: String::new(),
            text2: String::new(),
            text3: String::new(),
            text4: String::new(),
            text5: String::new(),
            text6: String::new(),
            text7: String::new(),
            text8: String::new(),
            choice: 0,
            choice2: 0,
            choice3: 0,
            choice4: 0,
            choices2: Vec::new(),
            choices3: Vec::new(),
            choices4: Vec::new(),
            checked: false,
            checked2: false,
            choices: Vec::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub enum Message {
    Poll,
    Action(Action),
    SetText(Field, String),
    SetBool(Field, bool),
    SetChoice(Field, usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refresh {
    None,
    Files,
    Tasks,
    Shares,
    Subscriptions,
    Backups,
    Cloud,
    Config,
    Everything,
}

#[derive(Clone, Debug)]
pub struct Op {
    pub done: String,
    pub refresh: Refresh,
}

#[derive(Debug, Clone)]
enum Tag {
    Accounts,
    Files {
        append: bool,
    },
    Search {
        append: bool,
    },
    Local {
        append: bool,
    },
    Downloads,
    Uploads,
    Transfers,
    Folders,
    Summary,
    Config,
    Encryption,
    Budget,
    BackupStatus,
    WatchCapability,
    ProxyStatus,
    ProxyTest,
    NotifyTest,
    FilePreviewUrl {
        name: String,
        size: u64,
    },
    FileOp(Op),
    ShareCreated,
    ShareExpireResult,
    ShareDetailModal(u64),
    QrCreate {
        attempt: u64,
    },
    QrPoll {
        attempt: u64,
    },
    CookieLogin {
        add: bool,
        attempt: u64,
    },
    LoginRefresh {
        attempt: u64,
        uid: u64,
        message: String,
        source: LoginSource,
    },
    Shares,
    Subscriptions,
    Backups,
    BackupTasks,
    BackupFiles(String),
    CloudTasks,
    CloudDetail(String),
    TaskDetail(String),
    SubscriptionRuns(String),
    SubscriptionRunItems(String),
    SharePassword(u64),
    ExportKey,
    ExportJson {
        label: String,
        filename: String,
    },
    ExportBundle,
    EncryptionGenerated,
    Op(Op),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LoginSource {
    Qr,
    Cookie,
}

struct Pending {
    generation: u64,
    tag: Tag,
    deadline: Option<Instant>,
}

#[derive(Debug, Clone)]
pub struct Notice {
    pub error: bool,
    pub text: String,
}

pub struct Root {
    pub backend: BackendClient,
    poll_timer: Option<ComponentTimer>,
    pub sidecar: SidecarState,
    pub startup_error: Option<String>,
    pub page: Page,
    pub generation: u64,
    pending: HashMap<u64, Pending>,
    pub accounts: Vec<AccountSummary>,
    pub active_uid: Option<u64>,
    pub readonly: bool,
    pub summary: TasksSummary,
    pub config: Value,
    pub settings: crate::models::SettingsForm,
    pub encryption: Value,
    pub budget: Value,
    pub backup_status: Value,
    pub watch_capability: Value,
    pub proxy_status: Value,
    pub remembered_dirs: HashMap<u64, String>,
    pub socket_connected: bool,
    pub socket_dirty: bool,
    pub notice: Option<Notice>,
    pub qr_loading: bool,
    pub qr_polling: bool,
    pub qr_error: Option<String>,
    pub qr_attempt: u64,
    pub cookie_loading: bool,
    pub cookie_error: Option<String>,
    pub cookie_attempt: u64,
    pub login_attempt: u64,
    pub login_confirming: bool,
    pub cookie_input: String,
    pub qr: Option<QrCode>,
    pub qr_image: Option<Vec<u8>>,
    pub qr_status: String,
    pub qr_next_poll: Option<Instant>,
    pub file_dir: String,
    pub file_page: u32,
    pub file_search: String,
    pub file_searching: bool,
    pub files: Vec<FileItem>,
    pub file_selected: HashSet<u64>,
    pub file_total: usize,
    pub file_has_more: bool,
    pub file_sort: String,
    pub file_desc: bool,
    pub file_loading: bool,
    pub file_error: Option<String>,
    pub local_root: String,
    pub local_path: String,
    pub local_page_num: usize,
    pub local_sort: String,
    pub local_desc: bool,
    pub local_entries: Vec<LocalEntry>,
    pub local_selected: HashSet<String>,
    pub local_loading: bool,
    pub local_error: Option<String>,
    pub local_has_more: bool,
    pub download_target: String,
    pub upload_remote: String,
    pub upload_encrypt: bool,
    pub pending_uploads: Vec<String>,
    pub pending_upload_is_folder: bool,
    pub downloads: Vec<TaskItem>,
    pub uploads: Vec<TaskItem>,
    pub transfers: Vec<TaskItem>,
    pub task_filter: TaskFilter,
    pub task_sort: String,
    pub task_desc: bool,
    pub tasks_error: Option<String>,
    pub subscriptions: Vec<Value>,
    pub subscription_runs: Vec<Value>,
    pub subscription_runs_for: Option<String>,
    pub subscription_run_filter: String,
    pub subscription_run_items: Vec<Value>,
    pub subscription_run_items_for: Option<String>,
    pub backups: Vec<Value>,
    pub backup_tasks: Vec<Value>,
    pub selected_backup: Option<String>,
    pub backup_files: Vec<Value>,
    pub backup_files_for: Option<String>,
    pub cloud_tasks: Vec<Value>,
    pub cloud_detail: Option<Value>,
    pub cloud_detail_for: Option<String>,
    pub shares: Vec<ShareRecord>,
    pub share_page: u32,
    pub share_total: u32,
    pub share_count: usize,
    pub share_has_more: bool,
    pub share_selected: HashSet<u64>,
    pub dialog: Option<DialogState>,
    pub task_detail: Option<Value>,
    pub task_detail_for: Option<String>,
    pub poll_ticks: u64,
    pub last_summary: Instant,
}

impl Root {
    pub fn active_account(&self) -> Option<&AccountSummary> {
        self.accounts
            .iter()
            .find(|account| Some(account.uid) == self.active_uid)
            .or_else(|| self.accounts.first())
    }

    pub fn selected_files(&self) -> Vec<&FileItem> {
        self.files
            .iter()
            .filter(|item| self.file_selected.contains(&item.fs_id))
            .collect()
    }

    pub fn selected_file_paths(&self) -> Vec<String> {
        selected_file_paths(&self.files, &self.file_selected)
    }

    pub fn task_for(&self, kind: TaskKind, id: &str) -> Option<&TaskItem> {
        let list = match kind {
            TaskKind::Download | TaskKind::Folder => &self.downloads,
            TaskKind::Upload => &self.uploads,
            TaskKind::Transfer => &self.transfers,
        };
        list.iter().find(|task| task.id == id)
    }

    pub fn account_choices(&self) -> Vec<String> {
        self.accounts
            .iter()
            .map(|account| format!("{} (UID {})", account.display_name(), account.uid))
            .collect()
    }

    pub fn notify(&mut self, text: impl Into<String>) {
        self.notice = Some(Notice {
            error: false,
            text: text.into(),
        });
    }

    pub fn fail(&mut self, text: impl Into<String>) {
        self.notice = Some(Notice {
            error: true,
            text: text.into(),
        });
    }

    fn invalidate(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.pending.clear();
    }

    fn request(&mut self, tag: Tag, method: Method, path: impl Into<String>, body: Option<Value>) {
        self.request_with_timeout(tag, method, path, body, None);
    }

    fn request_with_timeout(
        &mut self,
        tag: Tag,
        method: Method,
        path: impl Into<String>,
        body: Option<Value>,
        timeout: Option<Duration>,
    ) {
        let id = self.backend.request(method, path, body);
        let deadline = timeout.map(|timeout| Instant::now() + timeout);
        self.pending.insert(
            id,
            Pending {
                generation: self.generation,
                tag,
                deadline,
            },
        );
    }

    fn request_login(
        &mut self,
        tag: Tag,
        method: Method,
        path: impl Into<String>,
        body: Option<Value>,
    ) {
        let timeout = login_request_timeout(&tag);
        self.request_with_timeout(tag, method, path, body, timeout);
    }

    fn op(&mut self, method: Method, path: impl Into<String>, body: Option<Value>, op: Op) {
        self.request(Tag::Op(op), method, path, body);
    }

    pub fn refresh_accounts(&mut self) {
        self.request(Tag::Accounts, Method::Get, "/accounts/list", None);
    }

    pub fn refresh_summary(&mut self) {
        self.request(Tag::Summary, Method::Get, "/tasks/summary", None);
        self.last_summary = Instant::now();
    }

    pub fn refresh_config(&mut self) {
        self.request(Tag::Config, Method::Get, "/config", None);
    }

    pub fn refresh_page(&mut self) {
        match self.page {
            Page::Files => self.load_files(),
            Page::Local => self.load_local(),
            Page::Downloads => self.load_tasks(TaskKind::Download),
            Page::Uploads => self.load_tasks(TaskKind::Upload),
            Page::Transfers => self.load_tasks(TaskKind::Transfer),
            Page::ShareSync => self.load_subscriptions(),
            Page::AutoBackup => self.load_backups(),
            Page::CloudDl => self.load_cloud(),
            Page::Shares => self.load_shares(self.share_page),
            Page::Settings => {
                self.refresh_config();
                self.request(Tag::Encryption, Method::Get, "/encryption/status", None);
                self.request(Tag::Budget, Method::Get, "/budget", None);
                self.request(
                    Tag::WatchCapability,
                    Method::Get,
                    "/system/watch-capability",
                    None,
                );
                self.request(Tag::ProxyStatus, Method::Get, "/proxy/status", None);
            }
            Page::Login => {}
        }
        self.refresh_summary();
    }

    pub fn load_files(&mut self) {
        self.file_page = 1;
        self.load_files_page(1, false);
    }

    pub fn load_files_page(&mut self, page: u32, append: bool) {
        self.file_loading = !append;
        self.file_error = None;
        if self.file_searching {
            let key = url::form_urlencoded::byte_serialize(self.file_search.as_bytes())
                .collect::<String>();
            self.request(
                Tag::Search { append },
                Method::Get,
                format!("/files/search?key={key}&page={page}&num=200&recursion=1"),
                None,
            );
        } else {
            let dir =
                url::form_urlencoded::byte_serialize(self.file_dir.as_bytes()).collect::<String>();
            let order =
                url::form_urlencoded::byte_serialize(self.file_sort.as_bytes()).collect::<String>();
            self.request(
                Tag::Files { append },
                Method::Get,
                format!(
                    "/files?dir={dir}&page={page}&page_size=200&order={order}&desc={}",
                    self.file_desc
                ),
                None,
            );
        }
    }

    pub fn load_local(&mut self) {
        self.local_page_num = 0;
        self.load_local_page(0, false);
    }

    pub fn load_local_page(&mut self, page: usize, append: bool) {
        self.local_loading = !append;
        self.local_error = None;
        let path =
            url::form_urlencoded::byte_serialize(self.local_path.as_bytes()).collect::<String>();
        let order = if self.local_desc { "desc" } else { "asc" };
        self.request(
            Tag::Local { append },
            Method::Get,
            format!(
                "/local-files?path={path}&page={page}&page_size=200&sort_field={}&sort_order={order}",
                self.local_sort
            ),
            None,
        );
    }

    pub fn load_tasks(&mut self, kind: TaskKind) {
        self.tasks_error = None;
        let uid = self
            .active_uid
            .map(|uid| format!("?uid={uid}"))
            .unwrap_or_default();
        match kind {
            TaskKind::Download => self.request(
                Tag::Downloads,
                Method::Get,
                format!("/downloads/all{uid}"),
                None,
            ),
            TaskKind::Upload => {
                self.request(Tag::Uploads, Method::Get, format!("/uploads{uid}"), None)
            }
            TaskKind::Transfer => self.request(
                Tag::Transfers,
                Method::Get,
                format!("/transfers{uid}"),
                None,
            ),
            TaskKind::Folder => self.request(
                Tag::Folders,
                Method::Get,
                format!("/downloads/folders{uid}"),
                None,
            ),
        }
    }

    pub fn load_subscriptions(&mut self) {
        self.request(
            Tag::Subscriptions,
            Method::Get,
            "/share-sync/subscriptions",
            None,
        );
    }

    pub fn load_backups(&mut self) {
        self.request(Tag::Backups, Method::Get, "/autobackup/configs", None);
        self.request(Tag::BackupStatus, Method::Get, "/autobackup/status", None);
        if let Some(id) = self.selected_backup.clone() {
            self.load_backup_tasks(&id);
        }
    }

    pub fn load_backup_tasks(&mut self, id: &str) {
        self.request(
            Tag::BackupTasks,
            Method::Get,
            format!("/autobackup/configs/{id}/tasks?page=1&page_size=100"),
            None,
        );
    }

    pub fn load_cloud(&mut self) {
        self.request(Tag::CloudTasks, Method::Get, "/cloud-dl/tasks", None);
    }

    pub fn load_cloud_detail(&mut self, id: &str) {
        self.cloud_detail_for = Some(id.to_string());
        self.cloud_detail = None;
        self.request(
            Tag::CloudDetail(id.to_string()),
            Method::Get,
            format!("/cloud-dl/tasks/{id}"),
            None,
        );
    }

    pub fn load_subscription_runs(&mut self, id: &str) {
        self.subscription_runs_for = Some(id.to_string());
        self.subscription_runs.clear();
        self.subscription_run_items.clear();
        self.subscription_run_items_for = None;
        self.request(
            Tag::SubscriptionRuns(id.to_string()),
            Method::Get,
            format!("/share-sync/subscriptions/{id}/runs?page=1&page_size=50"),
            None,
        );
    }

    pub fn load_subscription_run_items(&mut self, run_id: &str) {
        self.subscription_run_items_for = Some(run_id.to_string());
        self.subscription_run_items.clear();
        self.request(
            Tag::SubscriptionRunItems(run_id.to_string()),
            Method::Get,
            format!("/share-sync/runs/{run_id}/items?page=1&page_size=100"),
            None,
        );
    }

    pub fn load_backup_files(&mut self, task_id: &str) {
        self.backup_files_for = Some(task_id.to_string());
        self.backup_files.clear();
        self.request(
            Tag::BackupFiles(task_id.to_string()),
            Method::Get,
            format!("/autobackup/tasks/{task_id}/files?page=1&page_size=200"),
            None,
        );
    }

    pub fn load_task_detail(&mut self, kind: TaskKind, id: &str) {
        let base = match kind {
            TaskKind::Download => "/downloads",
            TaskKind::Upload => "/uploads",
            TaskKind::Transfer => "/transfers",
            TaskKind::Folder => "/downloads/folder",
        };
        self.task_detail_for = Some(format!("{kind:?}:{id}"));
        self.task_detail = None;
        self.request(
            Tag::TaskDetail(format!("{kind:?}:{id}")),
            Method::Get,
            format!("{base}/{id}"),
            None,
        );
    }

    pub fn load_shares(&mut self, page: u32) {
        self.request(
            Tag::Shares,
            Method::Get,
            format!("/shares?page={page}"),
            None,
        );
    }

    fn poll_backend(&mut self) {
        self.expire_requests();
        let mut dirty = false;
        while let Some(event) = self.backend.try_recv() {
            match event {
                crate::backend::Event::State(state) => {
                    let was_ready = matches!(self.sidecar, SidecarState::Ready { .. });
                    self.sidecar = state.clone();
                    match state {
                        SidecarState::Ready { .. } => {
                            self.startup_error = None;
                            if !was_ready || self.accounts.is_empty() {
                                self.refresh_accounts();
                                self.refresh_config();
                                self.refresh_summary();
                            }
                            self.ensure_qr_started();
                        }
                        SidecarState::Restarting => {
                            self.notify("Sidecar 已退出，正在自动重启…");
                        }
                        SidecarState::Failed => {
                            if self.startup_error.is_none() {
                                self.startup_error = Some(
                                    "后端 Sidecar 启动失败。请查看数据目录下 logs\\sidecar.log。"
                                        .into(),
                                );
                            }
                        }
                        SidecarState::Starting => {}
                    }
                }
                crate::backend::Event::Failed(error) => {
                    self.startup_error = Some(error.clone());
                    self.fail(error);
                }
                crate::backend::Event::Response { id, result } => {
                    let Some(pending) = self.pending.remove(&id) else {
                        continue;
                    };
                    if pending.generation != self.generation {
                        continue;
                    }
                    if !self.login_tag_is_current(&pending.tag) {
                        continue;
                    }
                    match result {
                        Ok(value) => self.handle_response(pending.tag, value),
                        Err(error) => self.handle_error(pending.tag, error),
                    }
                }
                crate::backend::Event::SocketConnected => {
                    self.socket_connected = true;
                    self.socket_dirty = true;
                }
                crate::backend::Event::Socket(value) => {
                    self.socket_connected = true;
                    dirty |= self.merge_socket_event(value);
                }
            }
        }

        if dirty || self.socket_dirty {
            self.socket_dirty = false;
            if self.page != Page::Login {
                self.refresh_page();
            }
        }

        let interval = if self.busy() {
            Duration::from_secs(3)
        } else {
            Duration::from_secs(6)
        };
        if self.last_summary.elapsed() >= interval {
            self.refresh_summary();
        }

        if let Some(next) = self.qr_next_poll {
            if Instant::now() >= next {
                self.qr_next_poll = None;
                self.poll_qr_now();
            }
        }
    }

    fn expire_requests(&mut self) {
        let now = Instant::now();
        let expired: Vec<(u64, Tag)> = self
            .pending
            .iter()
            .filter(|(_, pending)| pending.deadline.is_some_and(|deadline| now >= deadline))
            .map(|(id, pending)| (*id, pending.tag.clone()))
            .collect();
        for (id, tag) in expired {
            let pending = self.pending.remove(&id);
            if pending
                .as_ref()
                .is_some_and(|pending| pending.generation != self.generation)
            {
                continue;
            }
            if !self.login_tag_is_current(&tag) {
                continue;
            }
            let message = login_timeout_message(&tag).to_string();
            self.handle_error(tag, message);
        }
    }

    fn login_tag_is_current(&self, tag: &Tag) -> bool {
        login_tag_is_current(
            tag,
            self.qr_attempt,
            self.cookie_attempt,
            self.login_attempt,
            self.login_confirming,
        )
    }

    fn busy(&self) -> bool {
        self.summary.download.active > 0
            || self.summary.upload.active > 0
            || self
                .downloads
                .iter()
                .chain(self.uploads.iter())
                .any(|task| is_active(&task.status))
    }

    fn merge_socket_event(&mut self, value: Value) -> bool {
        let kind = value
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if kind == "snapshot" {
            if let Some(list) = value.get("downloads").and_then(Value::as_array) {
                self.downloads = list
                    .iter()
                    .filter_map(|item| TaskItem::from_value(item, TaskKind::Download))
                    .collect();
            }
            if let Some(list) = value.get("uploads").and_then(Value::as_array) {
                self.uploads = list
                    .iter()
                    .filter_map(|item| TaskItem::from_value(item, TaskKind::Upload))
                    .collect();
            }
            if let Some(list) = value.get("transfers").and_then(Value::as_array) {
                self.transfers = list
                    .iter()
                    .filter_map(|item| TaskItem::from_value(item, TaskKind::Transfer))
                    .collect();
            }
            if let Some(list) = value.get("folders").and_then(Value::as_array) {
                self.downloads.extend(
                    list.iter()
                        .filter_map(|item| TaskItem::from_value(item, TaskKind::Folder)),
                );
                crate::models::sort_tasks(&mut self.downloads);
            }
            if let Some(list) = value.get("accounts").and_then(Value::as_array) {
                if let Ok(accounts) =
                    serde_json::from_value::<Vec<AccountSummary>>(Value::Array(list.clone()))
                {
                    self.accounts = accounts;
                }
            }
            if let Some(uid) = value.get("active_uid").and_then(Value::as_u64) {
                self.active_uid = Some(uid);
            }
            self.readonly = value
                .get("readonly_mode")
                .and_then(Value::as_bool)
                .unwrap_or(self.readonly);
            return false;
        }
        if kind == "event" {
            return self.merge_task_event(&value);
        }
        if kind == "event_batch" {
            let mut reload = false;
            if let Some(events) = value.get("events").and_then(Value::as_array) {
                for event in events {
                    reload |= self.merge_task_event(event);
                }
            }
            return reload;
        }
        false
    }

    fn merge_task_event(&mut self, event: &Value) -> bool {
        let category = event
            .get("category")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let payload = event.get("event").unwrap_or(&Value::Null);
        let event_type = payload
            .get("event_type")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if category == "account" {
            match event_type {
                "list_changed" => {
                    if let Some(accounts) = payload.get("accounts") {
                        if let Ok(accounts) =
                            serde_json::from_value::<Vec<AccountSummary>>(accounts.clone())
                        {
                            self.accounts = accounts;
                        }
                    }
                    if let Some(uid) = payload.get("active_uid").and_then(Value::as_u64) {
                        self.active_uid = Some(uid);
                    } else if payload.get("active_uid").is_some_and(Value::is_null) {
                        self.active_uid = None;
                    }
                }
                "switched" => {
                    self.active_uid = payload.get("new_active_uid").and_then(Value::as_u64);
                }
                _ => {}
            }
            return true;
        }

        let effect = match category {
            "download" => apply_task_event(&mut self.downloads, TaskKind::Download, payload),
            "folder" => apply_task_event(&mut self.downloads, TaskKind::Folder, payload),
            "upload" => apply_task_event(&mut self.uploads, TaskKind::Upload, payload),
            "transfer" => apply_task_event(&mut self.transfers, TaskKind::Transfer, payload),
            "backup" | "share_sync" | "cloud_dl" | "scan" => {
                return !matches!(
                    event_type,
                    "progress" | "encrypt_progress" | "file_progress"
                );
            }
            "budget" => return false,
            _ => return false,
        };
        matches!(
            effect,
            TaskEventEffect::Added | TaskEventEffect::Removed | TaskEventEffect::NeedsReload
        )
    }

    fn handle_error(&mut self, tag: Tag, error: String) {
        match tag {
            Tag::Files { .. } | Tag::Search { .. } => {
                self.file_loading = false;
                self.file_error = Some(error);
            }
            Tag::Local { .. } => {
                self.local_loading = false;
                self.local_error = Some(error);
            }
            Tag::QrPoll { attempt } if attempt == self.qr_attempt => {
                self.qr_polling = false;
                // 单次轮询超时/网络抖动不应让二维码状态永久停在错误上：
                // 保留已显示的二维码并自动重试，避免用户必须手动点“立即检查”。
                if self.qr.is_some() {
                    let text = format!("二维码状态查询失败，3 秒后自动重试：{error}");
                    self.qr_error = Some(text.clone());
                    self.qr_status = text;
                    self.qr_next_poll = Some(Instant::now() + Duration::from_secs(3));
                } else {
                    self.qr_error = Some(error.clone());
                    self.qr_status = error;
                }
            }
            Tag::QrCreate { attempt } if attempt == self.qr_attempt => {
                self.qr_loading = false;
                self.qr_error = Some(format!("获取二维码失败：{error}"));
                self.qr_status = format!("获取二维码失败：{error}");
            }
            Tag::CookieLogin { attempt, .. } if attempt == self.cookie_attempt => {
                self.cookie_loading = false;
                self.cookie_error = Some(format!("Cookie 登录失败：{error}"));
            }
            Tag::LoginRefresh {
                attempt, source, ..
            } if attempt == self.login_attempt => {
                self.login_confirming = false;
                let message = format!("登录成功，但刷新账号失败：{error}");
                match source {
                    LoginSource::Qr => {
                        self.qr_error = Some(message.clone());
                        self.qr_status = message;
                    }
                    LoginSource::Cookie => self.cookie_error = Some(message),
                }
            }
            _ => self.fail(error),
        }
    }

    fn handle_response(&mut self, tag: Tag, value: Value) {
        match tag {
            Tag::Accounts => {
                if let Ok(response) = serde_json::from_value::<AccountsResponse>(value) {
                    let had_accounts = !self.accounts.is_empty();
                    self.accounts = response.accounts;
                    self.active_uid = response
                        .active_uid
                        .or_else(|| self.accounts.first().map(|account| account.uid));
                    if !self.accounts.is_empty() && !had_accounts {
                        if self.page == Page::Login {
                            self.page = Page::Files;
                        }
                        self.refresh_page();
                    }
                    if self.accounts.is_empty() && self.page != Page::Login {
                        self.page = Page::Login;
                    }
                    self.ensure_qr_started();
                }
            }
            Tag::Files { append } => match envelope_data(value).and_then(|data| {
                serde_json::from_value::<FileListData>(data).map_err(|error| error.to_string())
            }) {
                Ok(data) => {
                    self.file_dir = if data.dir.is_empty() {
                        self.file_dir.clone()
                    } else {
                        data.dir
                    };
                    if let Some(uid) = self.active_uid {
                        if self.settings.ui_remember_path {
                            self.remembered_dirs.insert(uid, self.file_dir.clone());
                        }
                    }
                    if append {
                        self.files.extend(data.list);
                        self.file_total = self.files.len();
                    } else {
                        self.files = data.list;
                        self.file_total = data.total.max(self.files.len());
                        self.file_selected.clear();
                    }
                    self.file_page = data.page.max(self.file_page);
                    self.file_has_more = data.has_more;
                    self.file_loading = false;
                    self.file_error = None;
                }
                Err(error) => {
                    self.file_loading = false;
                    self.file_error = Some(error);
                }
            },
            Tag::Search { append } => match envelope_data(value).and_then(|data| {
                let has_more = data
                    .get("has_more")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                data.get("list")
                    .cloned()
                    .ok_or_else(|| "搜索结果格式无效".to_string())
                    .and_then(|list| {
                        serde_json::from_value::<Vec<FileItem>>(list)
                            .map(|items| (items, has_more))
                            .map_err(|error| error.to_string())
                    })
            }) {
                Ok((list, has_more)) => {
                    if append {
                        self.files.extend(list);
                    } else {
                        self.files = list;
                        self.file_selected.clear();
                    }
                    self.file_total = self.files.len();
                    self.file_has_more = has_more;
                    self.file_loading = false;
                    self.file_error = None;
                }
                Err(error) => {
                    self.file_loading = false;
                    self.file_error = Some(error);
                }
            },
            Tag::Local { append } => match envelope_data(value).and_then(|data| {
                serde_json::from_value::<LocalListData>(data).map_err(|error| error.to_string())
            }) {
                Ok(data) => {
                    if !data.current_path.is_empty() {
                        if self.local_root.is_empty() {
                            self.local_root = data.current_path.clone();
                        }
                        self.local_path = data.current_path;
                    }
                    if append {
                        self.local_entries.extend(data.entries);
                    } else {
                        self.local_entries = data.entries;
                        self.local_selected.clear();
                    }
                    self.local_has_more = data.has_more;
                    self.local_loading = false;
                    self.local_error = None;
                }
                Err(error) => {
                    self.local_loading = false;
                    self.local_error = Some(error);
                }
            },
            Tag::Downloads => match parse_task_list(value, TaskKind::Download) {
                Ok(mut tasks) => {
                    crate::models::sort_tasks_by(&mut tasks, &self.task_sort, self.task_desc);
                    self.downloads = tasks;
                }
                Err(error) => self.tasks_error = Some(error),
            },
            Tag::Uploads => match parse_task_list(value, TaskKind::Upload) {
                Ok(tasks) => self.uploads = tasks,
                Err(error) => self.tasks_error = Some(error),
            },
            Tag::Transfers => match parse_task_list(value, TaskKind::Transfer) {
                Ok(tasks) => self.transfers = tasks,
                Err(error) => self.tasks_error = Some(error),
            },
            Tag::Folders => match parse_task_list(value, TaskKind::Folder) {
                Ok(tasks) => self.downloads.extend(tasks),
                Err(error) => self.tasks_error = Some(error),
            },
            Tag::Summary => {
                if let Ok(data) = envelope_data(value) {
                    if let Ok(summary) = serde_json::from_value::<TasksSummary>(data) {
                        self.summary = summary;
                    }
                }
            }
            Tag::Config => {
                if let Ok(data) = envelope_data(value) {
                    self.settings = crate::models::SettingsForm::from_config(&data);
                    self.config = data;
                    if self.download_target.is_empty() {
                        self.download_target = self
                            .config
                            .pointer("/download/download_dir")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string();
                    }
                    if self.local_path.is_empty() {
                        self.local_path = self.download_target.clone();
                    }
                }
            }
            Tag::Encryption => {
                self.encryption = envelope_data(value).unwrap_or(Value::Null);
            }
            Tag::Budget => {
                self.budget = envelope_data(value).unwrap_or(Value::Null);
            }
            Tag::BackupStatus => {
                self.backup_status = envelope_data(value).unwrap_or(Value::Null);
            }
            Tag::WatchCapability => {
                self.watch_capability = envelope_data(value).unwrap_or(Value::Null);
            }
            Tag::ProxyStatus => {
                self.proxy_status = envelope_data(value).unwrap_or(Value::Null);
            }
            Tag::ProxyTest => match envelope_data(value) {
                Ok(data) => {
                    let ok = data
                        .get("success")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    if ok {
                        let latency = data
                            .get("latency_ms")
                            .and_then(Value::as_u64)
                            .map(|ms| format!("（延迟 {ms} ms）"))
                            .unwrap_or_default();
                        self.notify(format!("代理连通性测试成功{latency}"));
                    } else {
                        let err = data
                            .get("error")
                            .and_then(Value::as_str)
                            .unwrap_or("代理连接失败");
                        self.fail(format!("代理测试失败：{err}"));
                    }
                }
                Err(error) => self.fail(format!("代理测试失败：{error}")),
            },
            Tag::NotifyTest => match envelope_data(value) {
                Ok(data) => {
                    let ok = data
                        .get("success")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    let details = data
                        .get("results")
                        .and_then(Value::as_array)
                        .map(|arr| {
                            arr.iter()
                                .map(|item| {
                                    let ch = item
                                        .get("channel")
                                        .and_then(Value::as_str)
                                        .unwrap_or("channel");
                                    let ch_ok = item
                                        .get("success")
                                        .and_then(Value::as_bool)
                                        .unwrap_or(false);
                                    if ch_ok {
                                        format!("{ch}: 成功")
                                    } else {
                                        let e = item
                                            .get("error")
                                            .and_then(Value::as_str)
                                            .unwrap_or("失败");
                                        format!("{ch}: 失败 ({e})")
                                    }
                                })
                                .collect::<Vec<_>>()
                                .join("；")
                        })
                        .unwrap_or_default();
                    if ok {
                        self.notify(if details.is_empty() {
                            "测试通知发送成功".into()
                        } else {
                            format!("测试通知发送成功：{details}")
                        });
                    } else {
                        self.fail(if details.is_empty() {
                            "测试通知发送失败".into()
                        } else {
                            format!("测试通知发送失败：{details}")
                        });
                    }
                }
                Err(error) => self.fail(format!("测试通知失败：{error}")),
            },
            Tag::FilePreviewUrl { name, size } => match envelope_data(value) {
                Ok(data) => {
                    let url = data
                        .get("url")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string();
                    if url.is_empty() {
                        self.fail("未获取到文件直链");
                    } else {
                        let mut dialog =
                            DialogState::new(DialogKind::FilePreview, "文件预览 / 播放");
                        dialog.primary = "用默认程序 / 浏览器打开".into();
                        dialog.secondary = "关闭".into();
                        dialog.text1 = name;
                        dialog.text2 = url;
                        dialog.text3 = format!(
                            "大小：{}（可复制直链粘贴至 PotPlayer / VLC / MPV 播放，或点击下方直接打开）",
                            crate::models::format_size(size)
                        );
                        self.dialog = Some(dialog);
                    }
                }
                Err(error) => self.fail(format!("获取预览链接失败：{error}")),
            },
            Tag::FileOp(op) => match envelope_data(value) {
                Ok(data) => {
                    let kind = data.get("kind").and_then(Value::as_str).unwrap_or_default();
                    if kind == "failed" || kind == "partial" {
                        let msg = data
                            .get("message")
                            .or_else(|| data.get("error"))
                            .and_then(Value::as_str)
                            .unwrap_or("文件操作失败（可能存在同名冲突或风控限制）");
                        self.fail(msg.to_string());
                        self.load_files();
                    } else {
                        self.notify(op.done);
                        self.load_files();
                    }
                }
                Err(error) => self.fail(error),
            },
            Tag::ShareCreated => match envelope_data(value) {
                Ok(data) => {
                    let link = data
                        .get("link")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string();
                    let pwd = data
                        .get("pwd")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string();
                    let mut dialog = DialogState::new(DialogKind::ShareResult, "分享已创建");
                    dialog.primary = "复制链接和提取码".into();
                    dialog.secondary = "关闭".into();
                    dialog.text1 = link;
                    dialog.text2 = pwd;
                    dialog.text3 = "分享链接已创建成功，可直接复制发送。".into();
                    self.dialog = Some(dialog);
                    self.notify("分享已创建");
                    self.load_shares(self.share_page);
                }
                Err(error) => self.fail(format!("创建分享失败：{error}")),
            },
            Tag::ShareExpireResult => match envelope_data(value) {
                Ok(data) => {
                    let ok = data
                        .get("successCount")
                        .and_then(Value::as_u64)
                        .unwrap_or(0);
                    let failed = data.get("failedCount").and_then(Value::as_u64).unwrap_or(0);
                    if failed > 0 {
                        let first_err = data
                            .get("results")
                            .and_then(Value::as_array)
                            .and_then(|arr| {
                                arr.iter()
                                    .find_map(|item| item.get("error").and_then(Value::as_str))
                            })
                            .unwrap_or("部分分享修改失败");
                        self.fail(format!(
                            "修改有效期完成：成功 {ok} 条，失败 {failed} 条（{first_err}）"
                        ));
                    } else {
                        self.notify(format!("已修改 {ok} 条分享的有效期"));
                    }
                    self.load_shares(self.share_page);
                }
                Err(error) => self.fail(format!("修改有效期失败：{error}")),
            },
            Tag::ShareDetailModal(share_id) => match envelope_data(value) {
                Ok(data) => {
                    let pwd = data
                        .get("pwd")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string();
                    let shorturl = data
                        .get("shorturl")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string();
                    let fallback = self
                        .shares
                        .iter()
                        .find(|s| s.share_id == share_id)
                        .map(|s| {
                            if s.shortlink.starts_with("http") {
                                s.shortlink.clone()
                            } else {
                                format!(
                                    "https://pan.baidu.com/s/{}",
                                    s.shortlink.trim_start_matches('/')
                                )
                            }
                        })
                        .unwrap_or_default();
                    let mut dialog = DialogState::new(DialogKind::ShareResult, "分享详情");
                    dialog.primary = "复制链接和提取码".into();
                    dialog.secondary = "关闭".into();
                    dialog.text1 = if shorturl.is_empty() {
                        fallback
                    } else {
                        shorturl
                    };
                    dialog.text2 = pwd;
                    dialog.text3 = format!("分享 ID：{share_id}");
                    self.dialog = Some(dialog);
                }
                Err(error) => self.fail(format!("获取分享详情失败：{error}")),
            },
            Tag::QrCreate { attempt } if attempt == self.qr_attempt => {
                self.qr_loading = false;
                match envelope_data(value)
                    .and_then(|data| {
                        serde_json::from_value::<QrCode>(data).map_err(|error| error.to_string())
                    })
                    .and_then(|qr| {
                        decode_qr_image(&qr.image_base64)
                            .map(|bytes| (qr, bytes))
                            .ok_or_else(|| "二维码图片解码失败".to_string())
                    }) {
                    Ok((qr, bytes)) => {
                        self.qr_error = None;
                        self.qr_image = Some(bytes);
                        self.qr = Some(qr);
                        self.qr_status = "请使用百度 App 扫码".into();
                        self.qr_next_poll = Some(Instant::now());
                    }
                    Err(error) => {
                        self.qr = None;
                        self.qr_image = None;
                        self.qr_next_poll = None;
                        let message = format!("获取二维码失败：{error}");
                        self.qr_status = message.clone();
                        self.qr_error = Some(message);
                    }
                }
            }
            Tag::QrPoll { attempt } if attempt == self.qr_attempt => {
                self.qr_polling = false;
                match envelope_data(value).and_then(|data| {
                    serde_json::from_value::<QrStatus>(data).map_err(|error| error.to_string())
                }) {
                    Ok(status) => match status {
                        QrStatus::Waiting => {
                            self.qr_error = None;
                            self.qr_status = "等待扫码…".into();
                            self.qr_next_poll = Some(Instant::now() + Duration::from_secs(2));
                        }
                        QrStatus::Scanned => {
                            self.qr_error = None;
                            self.qr_status = "已扫码，请在手机上确认".into();
                            self.qr_next_poll = Some(Instant::now() + Duration::from_secs(1));
                        }
                        QrStatus::Success { user } => {
                            self.qr_next_poll = None;
                            self.qr_error = None;
                            self.begin_login_confirmation(
                                user.uid,
                                format!("账号添加成功：{}", user.username),
                                LoginSource::Qr,
                            );
                        }
                        QrStatus::Expired => {
                            self.qr_status = "二维码已过期，请刷新".into();
                            self.qr_error = Some("二维码已过期，请重新获取".into());
                            self.qr = None;
                            self.qr_image = None;
                        }
                        QrStatus::Failed { reason } => {
                            self.qr_status = format!("登录失败：{reason}");
                            self.qr_error = Some(format!("登录失败：{reason}"));
                            self.qr = None;
                            self.qr_image = None;
                        }
                    },
                    Err(error) => {
                        if self.qr.is_some() {
                            let message = format!("二维码状态查询失败，3 秒后自动重试：{error}");
                            self.qr_status = message.clone();
                            self.qr_error = Some(message);
                            self.qr_next_poll = Some(Instant::now() + Duration::from_secs(3));
                        } else {
                            self.qr_status = error.clone();
                            self.qr_error = Some(error);
                        }
                    }
                }
            }
            Tag::CookieLogin { add, attempt } if attempt == self.cookie_attempt => {
                self.cookie_loading = false;
                match envelope_with_message(value) {
                    Ok((data, warning)) => match serde_json::from_value::<PublicUserInfo>(data) {
                        Ok(user) => {
                            self.cookie_error = None;
                            let name = user.username;
                            let base = if name.is_empty() {
                                if add {
                                    "账号已添加".to_string()
                                } else {
                                    "登录成功".to_string()
                                }
                            } else if add {
                                format!("账号已添加：{name}")
                            } else {
                                format!("登录成功：{name}")
                            };
                            let message = match warning {
                                Some(warn) => format!("{base}（提示：{warn}）"),
                                None => base,
                            };
                            self.begin_login_confirmation(user.uid, message, LoginSource::Cookie);
                        }
                        Err(error) => {
                            self.cookie_loading = false;
                            self.cookie_error =
                                Some(format!("Cookie 登录响应缺少有效账号：{error}"));
                        }
                    },
                    Err(error) => {
                        self.cookie_loading = false;
                        self.cookie_error = Some(format!("Cookie 登录失败：{error}"));
                    }
                }
            }
            Tag::LoginRefresh {
                attempt,
                uid,
                message,
                source,
            } if attempt == self.login_attempt => {
                match serde_json::from_value::<AccountsResponse>(value) {
                    Ok(response) => match confirm_login_account(&response, uid) {
                        Ok(()) => {
                            self.accounts = response.accounts;
                            self.active_uid = response.active_uid;
                            self.complete_login(message);
                        }
                        Err(error) => {
                            self.login_confirming = false;
                            let message = format!("登录成功，但账号刷新未确认：{error}");
                            match source {
                                LoginSource::Qr => {
                                    self.qr_error = Some(message.clone());
                                    self.qr_status = message;
                                }
                                LoginSource::Cookie => self.cookie_error = Some(message),
                            }
                        }
                    },
                    Err(error) => {
                        self.login_confirming = false;
                        let message = format!("登录成功，但账号刷新响应无效：{error}");
                        match source {
                            LoginSource::Qr => {
                                self.qr_error = Some(message.clone());
                                self.qr_status = message;
                            }
                            LoginSource::Cookie => self.cookie_error = Some(message),
                        }
                    }
                }
            }
            Tag::Shares => {
                if let Ok(data) = envelope_data(value).and_then(|data| {
                    serde_json::from_value::<ShareListData>(data).map_err(|error| error.to_string())
                }) {
                    self.share_total = data.total;
                    self.share_count = if data.count > 0 {
                        data.count
                    } else {
                        data.list.len()
                    };
                    self.shares = data.list;
                    self.share_has_more = data.has_more;
                    self.share_page = data.page.max(1);
                    self.share_selected.clear();
                }
            }
            Tag::Subscriptions => {
                if let Ok(data) = envelope_data(value) {
                    self.subscriptions = data.as_array().cloned().unwrap_or_default();
                }
            }
            Tag::Backups => {
                if let Ok(data) = envelope_data(value) {
                    self.backups = data.as_array().cloned().unwrap_or_default();
                    if self.selected_backup.is_none() {
                        self.selected_backup = self
                            .backups
                            .first()
                            .and_then(|config| config.get("id"))
                            .and_then(Value::as_str)
                            .map(str::to_string);
                    }
                    if let Some(id) = self.selected_backup.clone() {
                        self.load_backup_tasks(&id);
                    }
                }
            }
            Tag::BackupTasks => {
                if let Ok(data) = envelope_data(value) {
                    self.backup_tasks = data
                        .get("tasks")
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default();
                }
            }
            Tag::CloudTasks => {
                if let Ok(data) = envelope_data(value) {
                    self.cloud_tasks = data
                        .get("tasks")
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default();
                }
            }
            Tag::CloudDetail(id) => {
                if self.cloud_detail_for.as_deref() == Some(id.as_str()) {
                    self.cloud_detail = envelope_data(value).ok();
                }
            }
            Tag::TaskDetail(id) => {
                if self.task_detail_for.as_deref() == Some(id.as_str()) {
                    self.task_detail = envelope_data(value).ok();
                }
            }
            Tag::BackupFiles(id) => {
                if self.backup_files_for.as_deref() == Some(id.as_str()) {
                    let data = envelope_data(value).unwrap_or(Value::Null);
                    self.backup_files = data
                        .get("file_tasks")
                        .or_else(|| data.get("files"))
                        .or_else(|| data.get("tasks"))
                        .and_then(Value::as_array)
                        .cloned()
                        .or_else(|| data.as_array().cloned())
                        .unwrap_or_default();
                }
            }
            Tag::SubscriptionRuns(id) => {
                if self.subscription_runs_for.as_deref() == Some(id.as_str()) {
                    let data = envelope_data(value).unwrap_or(Value::Null);
                    self.subscription_runs = data
                        .get("runs")
                        .and_then(Value::as_array)
                        .cloned()
                        .or_else(|| data.as_array().cloned())
                        .unwrap_or_default();
                }
            }
            Tag::SubscriptionRunItems(run_id) => {
                if self.subscription_run_items_for.as_deref() == Some(run_id.as_str()) {
                    let data = envelope_data(value).unwrap_or(Value::Null);
                    self.subscription_run_items = data
                        .get("items")
                        .and_then(Value::as_array)
                        .cloned()
                        .or_else(|| data.as_array().cloned())
                        .unwrap_or_default();
                }
            }
            Tag::ExportJson { label, filename } => match envelope_data(value) {
                Ok(data) => {
                    let dir = if !self.download_target.trim().is_empty() {
                        PathBuf::from(&self.download_target)
                    } else {
                        data_root().join("exports")
                    };
                    let _ = std::fs::create_dir_all(&dir);
                    let dest = dir.join(&filename);
                    let text = serde_json::to_string_pretty(&data).unwrap_or_default();
                    match std::fs::write(&dest, text) {
                        Ok(()) => self.notify(format!("{label}已导出到 {}", dest.display())),
                        Err(err) => self.fail(format!("导出{label}失败：{err}")),
                    }
                }
                Err(error) => self.fail(format!("导出{label}失败：{error}")),
            },
            Tag::ExportBundle => match envelope_data(value) {
                Ok(data) => {
                    let path = data.get("path").and_then(Value::as_str).unwrap_or_default();
                    self.notify(format!("解密数据包已导出到 {path}"));
                }
                Err(error) => self.fail(format!("导出解密数据包失败：{error}")),
            },
            Tag::EncryptionGenerated => match envelope_data(value) {
                Ok(data) => {
                    if let Some(key) = data.get("key").and_then(Value::as_str) {
                        let copied = crate::native::copy_to_clipboard(key);
                        self.notify(if copied {
                            "已生成加密密钥并自动复制到剪贴板，请妥善备份"
                        } else {
                            "已生成加密密钥，请及时导出备份"
                        });
                    } else {
                        self.notify("已生成加密密钥");
                    }
                    self.request(Tag::Encryption, Method::Get, "/encryption/status", None);
                }
                Err(error) => self.fail(format!("生成密钥失败：{error}")),
            },
            Tag::SharePassword(id) => {
                let _ = id;
                if let Ok(data) = envelope_data(value) {
                    let password = data.get("pwd").and_then(Value::as_str).unwrap_or_default();
                    if password.is_empty() {
                        self.notify("该分享没有提取码");
                    } else if crate::native::copy_to_clipboard(password) {
                        self.notify("提取码已复制");
                    } else {
                        self.fail("无法写入剪贴板");
                    }
                }
            }
            Tag::ExportKey => {
                if let Ok(data) = envelope_data(value) {
                    if let Some(key) = data.get("key").and_then(Value::as_str) {
                        if crate::native::copy_to_clipboard(key) {
                            self.notify("加密密钥已复制到剪贴板");
                        } else {
                            self.fail("无法写入剪贴板");
                        }
                    }
                }
            }
            Tag::Op(op) => match envelope_data(value) {
                Ok(_) => {
                    self.notify(op.done);
                    match op.refresh {
                        Refresh::None => {}
                        Refresh::Files => self.load_files(),
                        Refresh::Tasks => {
                            self.load_tasks(TaskKind::Download);
                            self.load_tasks(TaskKind::Upload);
                            self.load_tasks(TaskKind::Transfer);
                            self.refresh_summary();
                        }
                        Refresh::Shares => self.load_shares(self.share_page),
                        Refresh::Subscriptions => self.load_subscriptions(),
                        Refresh::Backups => self.load_backups(),
                        Refresh::Cloud => self.load_cloud(),
                        Refresh::Config => self.refresh_config(),
                        Refresh::Everything => {
                            self.invalidate();
                            self.refresh_accounts();
                            self.refresh_config();
                            self.refresh_page();
                        }
                    }
                }
                Err(error) => self.fail(error),
            },
            _ => {}
        }
    }

    fn ensure_row_selected(&mut self, index: usize) -> bool {
        let Some(item) = self.files.get(index) else {
            return false;
        };
        if !self.file_selected.contains(&item.fs_id) {
            self.file_selected.clear();
            self.file_selected.insert(item.fs_id);
        }
        true
    }

    fn on_action(&mut self, action: Action) {
        match action {
            Action::Navigate(page) => {
                self.page = page;
                self.notice = None;
                self.invalidate();
                if page != Page::Login {
                    self.refresh_page();
                } else {
                    self.cancel_login_requests();
                    self.ensure_qr_started();
                }
            }
            Action::Refresh => self.refresh_page(),
            Action::RefreshSummary => self.refresh_summary(),
            Action::ShowLogin => {
                self.page = Page::Login;
                self.notice = None;
                self.invalidate();
                self.cancel_login_requests();
                self.ensure_qr_started();
            }
            Action::ShowProfile => {
                let mut dialog = DialogState::new(DialogKind::UserProfile, "账号信息");
                dialog.primary = "退出当前账号".into();
                dialog.secondary = "关闭".into();
                self.dialog = Some(dialog);
            }
            Action::Logout => {
                let mut dialog = DialogState::new(DialogKind::ConfirmLogout, "退出当前账号");
                dialog.text1 =
                    "退出后需要重新扫码或导入 Cookie 才能再次使用该账号，确定继续？".into();
                self.dialog = Some(dialog);
            }
            Action::StartQr => {
                self.qr_attempt = self.qr_attempt.wrapping_add(1);
                self.qr_loading = true;
                self.qr_polling = false;
                self.qr_error = None;
                self.qr = None;
                self.qr_image = None;
                self.qr_next_poll = None;
                self.qr_status = "正在获取二维码…".into();
                self.request_login(
                    Tag::QrCreate {
                        attempt: self.qr_attempt,
                    },
                    Method::Post,
                    "/auth/qrcode/generate",
                    Some(json!({})),
                );
            }
            Action::PollQr => self.poll_qr_now(),
            Action::CookieLogin => self.cookie_login(false),
            Action::AddAccountCookie => self.cookie_login(true),
            Action::SwitchAccount(uid) => {
                if self.active_uid == Some(uid) {
                    return;
                }
                if let Some(prev_uid) = self.active_uid {
                    if self.settings.ui_remember_path {
                        self.remembered_dirs.insert(prev_uid, self.file_dir.clone());
                    }
                }
                self.file_dir = if self.settings.ui_remember_path {
                    self.remembered_dirs
                        .get(&uid)
                        .cloned()
                        .unwrap_or_else(|| "/".into())
                } else {
                    "/".into()
                };
                self.file_searching = false;
                self.file_search.clear();
                self.file_selected.clear();
                self.share_page = 1;
                self.share_selected.clear();
                self.cloud_detail = None;
                self.cloud_detail_for = None;
                self.task_detail = None;
                self.task_detail_for = None;
                self.request(
                    Tag::Op(Op {
                        done: "账号已切换".into(),
                        refresh: Refresh::Everything,
                    }),
                    Method::Post,
                    "/accounts/switch",
                    Some(json!({ "uid": uid })),
                );
            }
            Action::DeleteAccount(uid) => {
                self.dialog = Some({
                    let mut dialog =
                        DialogState::new(DialogKind::ConfirmDeleteAccount(uid), "删除账号");
                    dialog.text1 = "删除后需要重新登录该账号，确定继续？".into();
                    dialog.checked = true;
                    dialog
                });
            }
            Action::FileOpen(index) => {
                if let Some(item) = self.files.get(index).cloned() {
                    if item.is_dir() {
                        self.file_dir = item.path;
                        self.file_searching = false;
                        self.file_search.clear();
                        self.invalidate();
                        self.load_files();
                    } else {
                        self.on_action(Action::FilePreviewRow(index));
                    }
                }
            }
            Action::FilePreviewRow(index) => {
                if let Some(item) = self.files.get(index).cloned() {
                    if item.is_dir() {
                        self.on_action(Action::FileOpen(index));
                        return;
                    }
                    let encoded = url::form_urlencoded::byte_serialize(item.path.as_bytes())
                        .collect::<String>();
                    self.request(
                        Tag::FilePreviewUrl {
                            name: item.display_name().to_string(),
                            size: item.display_size(),
                        },
                        Method::Get,
                        format!("/files/download?fs_id={}&path={encoded}", item.fs_id),
                        None,
                    );
                }
            }
            Action::FileDownloadRow(index) => {
                if self.ensure_row_selected(index) {
                    self.on_action(Action::FileDownload);
                }
            }
            Action::FileRenameRow(index) => {
                if let Some(item) = self.files.get(index) {
                    self.file_selected.clear();
                    self.file_selected.insert(item.fs_id);
                    self.on_action(Action::FileRename);
                }
            }
            Action::FileShareRow(index) => {
                if self.ensure_row_selected(index) {
                    self.on_action(Action::FileShare);
                }
            }
            Action::FileDeleteRow(index) => {
                if self.ensure_row_selected(index) {
                    self.on_action(Action::FileDelete);
                }
            }
            Action::FileCopyRow(index) => {
                if self.ensure_row_selected(index) {
                    self.on_action(Action::FileCopy);
                }
            }
            Action::FileMoveRow(index) => {
                if self.ensure_row_selected(index) {
                    self.on_action(Action::FileMove);
                }
            }
            Action::FileCrossCopyRow(index) => {
                if self.ensure_row_selected(index) {
                    self.on_action(Action::FileCrossCopy);
                }
            }
            Action::FileCrossMoveRow(index) => {
                if self.ensure_row_selected(index) {
                    self.on_action(Action::FileCrossMove);
                }
            }
            Action::FileCrossDownloadRow(index) => {
                if self.ensure_row_selected(index) {
                    self.on_action(Action::FileCrossDownload);
                }
            }
            Action::FileDir(dir) => {
                self.file_dir = dir;
                self.file_searching = false;
                self.file_search.clear();
                self.invalidate();
                self.load_files();
            }
            Action::FileUp => {
                self.file_dir = crate::models::parent_path(&self.file_dir);
                self.file_searching = false;
                self.invalidate();
                self.load_files();
            }
            Action::FileSearch => {
                self.file_searching = !self.file_search.trim().is_empty();
                self.invalidate();
                self.load_files();
            }
            Action::FileClearSearch => {
                self.file_search.clear();
                self.file_searching = false;
                self.load_files();
            }
            Action::FileSort(field) => {
                if self.file_sort == field {
                    self.file_desc = !self.file_desc;
                } else {
                    self.file_sort = field;
                    self.file_desc = false;
                }
                self.load_files();
            }
            Action::FileToggle(index) => {
                if let Some(item) = self.files.get(index) {
                    if !self.file_selected.insert(item.fs_id) {
                        self.file_selected.remove(&item.fs_id);
                    }
                }
            }
            Action::FileToggleSelectAll => {
                if !self.files.is_empty() && self.file_selected.len() == self.files.len() {
                    self.file_selected.clear();
                } else {
                    self.file_selected = self.files.iter().map(|item| item.fs_id).collect();
                }
            }
            Action::FileLoadMore => {
                if self.file_has_more && !self.file_loading {
                    let next = self.file_page + 1;
                    self.file_page = next;
                    self.load_files_page(next, true);
                }
            }
            Action::FileNewFolder => {
                let mut dialog = DialogState::new(DialogKind::NewFolder, "新建目录");
                dialog.title = format!("在 {} 中新建目录", self.file_dir);
                self.dialog = Some(dialog);
            }
            Action::FileRename => {
                let selected = self.selected_files();
                let Some(item) = selected.first() else {
                    self.fail("请先选择要重命名的文件");
                    return;
                };
                if item.is_any_encrypted() {
                    self.fail("暂不支持重命名加密文件或加密文件夹");
                    return;
                }
                let mut dialog = DialogState::new(DialogKind::Rename, "重命名");
                dialog.text1 = item.display_name().to_string();
                dialog.text2 = item.path.clone();
                self.dialog = Some(dialog);
            }
            Action::FileDownload => {
                if self.selected_files().is_empty() {
                    self.fail("请先选择要下载的文件");
                    return;
                }
                let items: Vec<Value> = self
                    .selected_files()
                    .into_iter()
                    .map(|item| {
                        json!({
                            "fs_id": item.fs_id,
                            "path": item.path,
                            "name": item.server_filename,
                            "is_dir": item.is_dir(),
                            "size": if item.is_dir() { Value::Null } else { json!(item.size) },
                            "original_name": if item.is_any_encrypted() {
                                item.original_name.clone()
                            } else {
                                None
                            },
                        })
                    })
                    .collect();
                let target = if self.settings.download_ask_each_time {
                    match crate::native::pick_folder() {
                        Some(path) => path.to_string_lossy().to_string(),
                        None => return,
                    }
                } else if self.download_target.is_empty() {
                    self.config
                        .pointer("/download/download_dir")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string()
                } else {
                    self.download_target.clone()
                };
                if target.is_empty() {
                    self.fail("请先在设置或下载页配置下载目录");
                    return;
                }
                self.op(
                    Method::Post,
                    "/downloads/batch",
                    Some(json!({
                        "items": items,
                        "target_dir": target,
                        "conflict_strategy": self.settings.download_conflict,
                    })),
                    Op {
                        done: "下载任务已创建".into(),
                        refresh: Refresh::Tasks,
                    },
                );
            }
            Action::FileShare => {
                if self.selected_files().is_empty() {
                    self.fail("请先选择要分享的文件");
                    return;
                }
                let mut dialog = DialogState::new(DialogKind::Share, "创建分享");
                dialog.choices = vec![
                    "永久有效".into(),
                    "1 天".into(),
                    "7 天".into(),
                    "30 天".into(),
                ];
                dialog.choice = 2; // 默认 7 天
                dialog.text2 = String::new();
                dialog.text3 = format!("已选择 {} 个项目", self.file_selected.len());
                self.dialog = Some(dialog);
            }
            Action::FileDelete => {
                if self.selected_files().is_empty() {
                    self.fail("请先选择要删除的文件");
                    return;
                }
                let count = self.file_selected.len();
                self.dialog = Some(DialogState::new(DialogKind::ConfirmDeleteFiles, "删除文件"));
                if let Some(dialog) = self.dialog.as_mut() {
                    dialog.text1 =
                        format!("将从网盘删除 {count} 个项目，删除后可在百度网盘回收站找回。");
                }
            }
            kind @ (Action::FileCopy | Action::FileMove) => {
                if self.selected_files().is_empty() {
                    self.fail("请先选择文件");
                    return;
                }
                if self
                    .selected_files()
                    .iter()
                    .any(|item| item.is_any_encrypted())
                {
                    self.fail("暂不支持复制或移动加密文件/文件夹");
                    return;
                }
                let moving = matches!(kind, Action::FileMove);
                let mut dialog = DialogState::new(
                    if moving {
                        DialogKind::Move
                    } else {
                        DialogKind::Copy
                    },
                    if moving { "移动到" } else { "复制到" },
                );
                dialog.text1 = self.file_dir.clone();
                self.dialog = Some(dialog);
            }
            kind @ (Action::FileCrossCopy | Action::FileCrossMove | Action::FileCrossDownload) => {
                if self.selected_files().is_empty() {
                    self.fail("请先选择文件");
                    return;
                }
                if self
                    .selected_files()
                    .iter()
                    .any(|item| item.is_any_encrypted())
                {
                    self.fail("暂不支持对加密文件/文件夹执行跨账号操作");
                    return;
                }
                let others = other_accounts(&self.accounts, self.active_uid);
                if others.is_empty() {
                    self.fail("跨账号操作需要至少登录两个账号，请先添加其他账号");
                    return;
                }
                let dialog_kind = match kind {
                    Action::FileCrossCopy => DialogKind::CrossCopy,
                    Action::FileCrossMove => DialogKind::CrossMove,
                    _ => DialogKind::CrossDownload,
                };
                let title = match kind {
                    Action::FileCrossCopy => "跨账号复制",
                    Action::FileCrossMove => "跨账号移动",
                    _ => "用其他账号下载",
                };
                let mut dialog = DialogState::new(dialog_kind.clone(), title);
                dialog.choices = others
                    .into_iter()
                    .map(|account| format!("{} (UID {})", account.display_name(), account.uid))
                    .collect();
                dialog.text1 = if dialog_kind == DialogKind::CrossDownload {
                    self.download_target.clone()
                } else {
                    "/".into()
                };
                self.dialog = Some(dialog);
            }
            Action::FileUpload => self.upload_files(),
            Action::FileUploadFolder => self.upload_folder(),
            Action::FileUploadOptions => {
                let mut dialog = DialogState::new(DialogKind::UploadOptions, "上传选项");
                dialog.text1 = if self.upload_remote.is_empty() {
                    self.file_dir.clone()
                } else {
                    self.upload_remote.clone()
                };
                dialog.checked = self.upload_encrypt;
                dialog.checked2 = self.settings.upload_skip_rapid_upload;
                dialog.choice = upload_conflict_index(&self.settings.upload_conflict);
                dialog.choices = vec![
                    "智能去重（相同秒传，不同重命名）".into(),
                    "自动重命名".into(),
                    "覆盖同名文件".into(),
                ];
                self.dialog = Some(dialog);
            }
            Action::LocalOpen(index) => {
                if let Some(entry) = self.local_entries.get(index).cloned() {
                    if entry.is_dir() {
                        self.local_path = entry.path;
                        self.invalidate();
                        self.load_local();
                    } else {
                        self.on_action(Action::LocalPreview(index));
                    }
                }
            }
            Action::LocalPreview(index) => {
                if let Some(entry) = self.local_entries.get(index) {
                    if entry.is_dir() {
                        self.on_action(Action::LocalOpen(index));
                    } else if !crate::native::open_shell_target(&entry.path) {
                        self.fail(format!("无法打开本地文件：{}", entry.path));
                    }
                }
            }
            Action::LocalUp => {
                if !self.local_path.is_empty() {
                    let current = PathBuf::from(&self.local_path);
                    let root = PathBuf::from(&self.local_root);
                    if !self.local_root.is_empty() && current == root {
                        self.notify("已位于下载根目录");
                        return;
                    }
                    if let Some(parent) = current.parent() {
                        if !self.local_root.is_empty() && !parent.starts_with(&root) {
                            self.local_path = self.local_root.clone();
                        } else {
                            self.local_path = parent.to_string_lossy().to_string();
                        }
                        self.invalidate();
                        self.load_local();
                    }
                }
            }
            Action::LocalToggle(index) => {
                if let Some(entry) = self.local_entries.get(index) {
                    if !self.local_selected.insert(entry.id.clone()) {
                        self.local_selected.remove(&entry.id);
                    }
                }
            }
            Action::LocalToggleSelectAll => {
                if !self.local_entries.is_empty()
                    && self.local_selected.len() == self.local_entries.len()
                {
                    self.local_selected.clear();
                } else {
                    self.local_selected = self
                        .local_entries
                        .iter()
                        .map(|entry| entry.id.clone())
                        .collect();
                }
            }
            Action::LocalSort(field) => {
                if self.local_sort == field {
                    self.local_desc = !self.local_desc;
                } else {
                    self.local_sort = field;
                    self.local_desc = false;
                }
                self.load_local();
            }
            Action::LocalLoadMore => {
                if self.local_has_more && !self.local_loading {
                    let next = self.local_page_num + 1;
                    self.local_page_num = next;
                    self.load_local_page(next, true);
                }
            }
            Action::LocalDelete => {
                if self.local_selected.is_empty() {
                    self.fail("请先选择要删除的本地文件");
                    return;
                }
                let count = self.local_selected.len();
                let mut dialog =
                    DialogState::new(DialogKind::ConfirmDeleteLocalFiles, "删除本地文件");
                dialog.text1 = format!("将永久删除磁盘上的 {count} 个项目，此操作不可撤销。");
                self.dialog = Some(dialog);
            }
            Action::LocalUploadSelected => {
                let files: Vec<(String, String)> = self
                    .local_entries
                    .iter()
                    .filter(|entry| self.local_selected.contains(&entry.id) && !entry.is_dir())
                    .map(|entry| {
                        let name = entry.name.clone();
                        let remote = join_remote(&self.file_dir, &name);
                        (entry.path.clone(), remote)
                    })
                    .collect();
                if files.is_empty() {
                    self.fail("请选择要上传到网盘的本地文件（不含目录）");
                    return;
                }
                self.op(
                    Method::Post,
                    "/uploads/batch",
                    Some(json!({
                        "files": files,
                        "encrypt": self.upload_encrypt,
                        "conflict_strategy": self.settings.upload_conflict,
                        "skip_rapid_upload": self.settings.upload_skip_rapid_upload,
                    })),
                    Op {
                        done: "上传任务已创建".into(),
                        refresh: Refresh::Tasks,
                    },
                );
            }
            Action::TaskFilterChanged(filter) => self.task_filter = filter,
            Action::TaskSort(field) => {
                if self.task_sort == field {
                    self.task_desc = !self.task_desc;
                } else {
                    self.task_sort = field;
                    self.task_desc = false;
                }
                crate::models::sort_tasks_by(&mut self.downloads, &self.task_sort, self.task_desc);
                crate::models::sort_tasks_by(&mut self.uploads, &self.task_sort, self.task_desc);
                crate::models::sort_tasks_by(&mut self.transfers, &self.task_sort, self.task_desc);
            }
            Action::TaskDetail(kind, id) => self.load_task_detail(kind, &id),
            Action::TaskScanCancel(kind, id) => {
                let (method, path) = match kind {
                    TaskKind::Upload => (Method::Post, format!("/uploads/scan/{id}/cancel")),
                    _ => (Method::Delete, format!("/downloads/folder/{id}")),
                };
                self.op(
                    method,
                    path,
                    None,
                    Op {
                        done: "已请求取消扫描/文件夹任务".into(),
                        refresh: Refresh::Tasks,
                    },
                );
            }
            Action::TaskSkipped(kind, id) => {
                if !matches!(kind, TaskKind::Folder) {
                    self.fail("仅文件夹下载任务支持查看跳过明细");
                    return;
                }
                let path = format!("/downloads/folder/{id}/skipped");
                self.task_detail_for = Some(format!("{kind:?}:{id}:skipped"));
                self.task_detail = None;
                self.request(
                    Tag::TaskDetail(format!("{kind:?}:{id}:skipped")),
                    Method::Get,
                    path,
                    None,
                );
            }
            Action::TaskOpenFolder => {
                let target = if !self.download_target.trim().is_empty() {
                    self.download_target.clone()
                } else {
                    self.config
                        .pointer("/download/download_dir")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string()
                };
                if target.is_empty() {
                    self.fail("尚未配置下载目录");
                } else {
                    self.op(
                        Method::Post,
                        "/system/open-folder",
                        Some(json!({ "path": target })),
                        Op {
                            done: "已打开下载目录".into(),
                            refresh: Refresh::None,
                        },
                    );
                }
            }
            Action::TaskOpenLocal(kind, id) => {
                let path = self
                    .task_for(kind, &id)
                    .map(|task| task.local_path.clone())
                    .filter(|p| !p.is_empty())
                    .unwrap_or_else(|| self.download_target.clone());
                if path.is_empty() {
                    self.fail("该任务没有本地路径");
                } else {
                    self.op(
                        Method::Post,
                        "/system/open-folder",
                        Some(json!({ "path": path })),
                        Op {
                            done: "已打开文件所在目录".into(),
                            refresh: Refresh::None,
                        },
                    );
                }
            }
            Action::TaskOpenRemote(kind, id) => {
                let path = self.task_for(kind, &id).and_then(|task| {
                    if task.remote_path.starts_with('/') {
                        Some(task.remote_path.clone())
                    } else {
                        remote_from_detail(&task.detail)
                    }
                });
                if let Some(path) = path {
                    self.file_dir = crate::models::parent_path(&path);
                    self.file_searching = false;
                    self.page = Page::Files;
                    self.invalidate();
                    self.load_files();
                } else {
                    self.fail("任务中未包含可定位的网盘路径");
                }
            }
            kind @ (Action::TaskPause(_, _) | Action::TaskResume(_, _)) => {
                let (task_kind, id) = match &kind {
                    Action::TaskPause(kind, id) | Action::TaskResume(kind, id) => (*kind, id),
                    _ => unreachable!(),
                };
                let command = if matches!(kind, Action::TaskPause(_, _)) {
                    "pause"
                } else {
                    "resume"
                };
                let path = task_action_path(task_kind, id, command);
                if let Some(path) = path {
                    self.op(
                        Method::Post,
                        path,
                        None,
                        Op {
                            done: if command == "pause" {
                                "任务已暂停".into()
                            } else {
                                "任务已继续".into()
                            },
                            refresh: Refresh::Tasks,
                        },
                    );
                }
            }
            Action::TaskDelete(kind, id) => {
                let mut dialog =
                    DialogState::new(DialogKind::ConfirmDeleteTask(kind, id), "删除任务");
                dialog.text1 = "确定删除该任务？".into();
                dialog.checked = false;
                self.dialog = Some(dialog);
            }
            Action::TaskCancelTransfer(id) => {
                let mut dialog =
                    DialogState::new(DialogKind::ConfirmCancelTransfer(id), "取消转存");
                dialog.text1 = "确定取消该转存任务？".into();
                self.dialog = Some(dialog);
            }
            Action::TaskClearFailed(kind) => {
                let mut dialog =
                    DialogState::new(DialogKind::ConfirmClearFailed(kind), "清除失败任务");
                dialog.text1 = "确定清除当前列表中的所有失败任务记录？".into();
                self.dialog = Some(dialog);
            }
            Action::TaskClearCompleted(kind) => {
                let mut dialog =
                    DialogState::new(DialogKind::ConfirmClearCompleted(kind), "清除已完成任务");
                dialog.text1 = "确定清除当前列表中的所有已完成任务记录？".into();
                self.dialog = Some(dialog);
            }
            Action::TaskBatchPause(kind) => {
                let path = match kind {
                    TaskKind::Upload => "/uploads/batch/pause",
                    _ => "/downloads/batch/pause",
                };
                self.op(
                    Method::Post,
                    path,
                    Some(json!({ "all": true, "uid": self.active_uid })),
                    Op {
                        done: "已全部暂停".into(),
                        refresh: Refresh::Tasks,
                    },
                );
            }
            Action::TaskBatchResume(kind) => {
                let path = match kind {
                    TaskKind::Upload => "/uploads/batch/resume",
                    _ => "/downloads/batch/resume",
                };
                self.op(
                    Method::Post,
                    path,
                    Some(json!({ "all": true, "uid": self.active_uid })),
                    Op {
                        done: "已全部继续".into(),
                        refresh: Refresh::Tasks,
                    },
                );
            }
            Action::TransferAdd => {
                let mut dialog = DialogState::new(DialogKind::Transfer, "新建转存");
                dialog.text3 = if self.page == Page::Files && !self.file_dir.is_empty() {
                    self.file_dir.clone()
                } else {
                    "/".into()
                };
                dialog.text4 = self.download_target.clone();
                dialog.choices = self.account_choices();
                dialog.choice = self
                    .accounts
                    .iter()
                    .position(|a| Some(a.uid) == self.active_uid)
                    .unwrap_or(0);
                dialog.checked = self.settings.transfer_default_behavior == "transfer_and_download";
                self.dialog = Some(dialog);
            }
            Action::ShareDirectAdd => {
                let mut dialog = DialogState::new(DialogKind::ShareDirectDownload, "分享直下");
                dialog.text3 = self.download_target.clone();
                self.dialog = Some(dialog);
            }
            Action::SubscriptionAdd => {
                let mut dialog = DialogState::new(DialogKind::NewSubscription, "新建分享订阅");
                dialog.choices = vec!["网盘目标".into(), "本地目标".into(), "网盘 + 本地".into()];
                dialog.choices2 = vec![
                    "固定间隔".into(),
                    "每日定时".into(),
                    "Cron".into(),
                    "禁用轮询".into(),
                ];
                dialog.choices3 = self.account_choices();
                dialog.choices4 = vec!["覆盖".into(), "自动重命名".into(), "跳过".into()];
                dialog.text4 = "1800".into();
                dialog.text5 = "/".into();
                dialog.text6 = self.download_target.clone();
                dialog.checked2 = true;
                self.dialog = Some(dialog);
            }
            Action::SubscriptionEdit(id) => {
                if let Some(sub) = self
                    .subscriptions
                    .iter()
                    .find(|sub| sub.get("id").and_then(Value::as_str) == Some(id.as_str()))
                {
                    let mut dialog = DialogState::new(DialogKind::EditSubscription, "编辑分享订阅");
                    dialog.id = id;
                    dialog.text1 = string_at(sub, "/name");
                    dialog.text2 = string_at(sub, "/share_url");
                    dialog.text3 = string_at(sub, "/password");
                    let mode = string_at(sub, "/poll_config/mode");
                    let poll_enabled = sub
                        .pointer("/poll_config/enabled")
                        .and_then(Value::as_bool)
                        .unwrap_or(true);
                    dialog.choices2 = vec![
                        "固定间隔".into(),
                        "每日定时".into(),
                        "Cron".into(),
                        "禁用轮询".into(),
                    ];
                    dialog.choice2 = if !poll_enabled || mode == "disabled" {
                        3
                    } else {
                        match mode.as_str() {
                            "scheduled" => 1,
                            "cron" => 2,
                            _ => 0,
                        }
                    };
                    dialog.text4 = match mode.as_str() {
                        "scheduled" => format!(
                            "{:02}:{:02}",
                            sub.pointer("/poll_config/schedule_hour")
                                .and_then(Value::as_u64)
                                .unwrap_or(3),
                            sub.pointer("/poll_config/schedule_minute")
                                .and_then(Value::as_u64)
                                .unwrap_or(0)
                        ),
                        "cron" => string_at(sub, "/poll_config/cron_expr"),
                        _ => sub
                            .pointer("/poll_config/interval_secs")
                            .and_then(Value::as_u64)
                            .unwrap_or(1800)
                            .to_string(),
                    };
                    let targets = sub.get("targets").and_then(Value::as_array);
                    let netdisk = targets
                        .and_then(|targets| {
                            targets.iter().find(|target| {
                                target.get("kind").and_then(Value::as_str) == Some("netdisk")
                            })
                        })
                        .cloned();
                    let local = targets
                        .and_then(|targets| {
                            targets.iter().find(|target| {
                                target.get("kind").and_then(Value::as_str) == Some("local")
                            })
                        })
                        .cloned();
                    dialog.choice = match (netdisk.is_some(), local.is_some()) {
                        (true, true) => 2,
                        (false, true) => 1,
                        _ => 0,
                    };
                    dialog.text5 = netdisk
                        .as_ref()
                        .map(|target| string_at(target, "/remote_path"))
                        .unwrap_or_else(|| "/".into());
                    dialog.text6 = local
                        .as_ref()
                        .map(|target| string_at(target, "/local_path"))
                        .unwrap_or_default();
                    let target_uid = netdisk
                        .as_ref()
                        .and_then(|target| target.get("account_uid"))
                        .and_then(Value::as_u64)
                        .or_else(|| {
                            local
                                .as_ref()
                                .and_then(|target| target.get("download_uid"))
                                .and_then(Value::as_u64)
                        });
                    dialog.choices3 = self.account_choices();
                    dialog.choice3 = target_uid
                        .and_then(|uid| self.accounts.iter().position(|account| account.uid == uid))
                        .unwrap_or(0);
                    dialog.choices4 = vec!["覆盖".into(), "自动重命名".into(), "跳过".into()];
                    dialog.choice4 = match string_at(sub, "/conflict_strategy").as_str() {
                        "versioned" | "auto_rename" => 1,
                        "skip" => 2,
                        _ => 0,
                    };
                    dialog.text7 = join_lines(sub.get("include_paths"));
                    dialog.text8 = join_lines(sub.get("exclude_patterns"));
                    dialog.checked = sub
                        .get("delete_missing")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    dialog.checked2 = sub.get("enabled").and_then(Value::as_bool).unwrap_or(true);
                    self.dialog = Some(dialog);
                }
            }
            Action::SubscriptionRuns(id) => self.load_subscription_runs(&id),
            Action::SubscriptionRunItems(run_id) => self.load_subscription_run_items(&run_id),
            Action::SubscriptionToggle(id, enabled) => {
                let command = if enabled { "enable" } else { "disable" };
                self.op(
                    Method::Post,
                    format!("/share-sync/subscriptions/{id}/{command}"),
                    None,
                    Op {
                        done: if enabled {
                            "订阅已启用".into()
                        } else {
                            "订阅已禁用".into()
                        },
                        refresh: Refresh::Subscriptions,
                    },
                );
            }
            Action::SubscriptionTrigger(id) => self.op(
                Method::Post,
                format!("/share-sync/subscriptions/{id}/trigger"),
                None,
                Op {
                    done: "已触发同步".into(),
                    refresh: Refresh::Subscriptions,
                },
            ),
            Action::SubscriptionResume(id) => self.op(
                Method::Post,
                format!("/share-sync/subscriptions/{id}/resume"),
                None,
                Op {
                    done: "已清除失效标记并恢复订阅".into(),
                    refresh: Refresh::Subscriptions,
                },
            ),
            Action::SubscriptionDelete(id) => {
                self.dialog = Some(DialogState::new(
                    DialogKind::ConfirmDeleteSubscription(id),
                    "删除订阅",
                ))
            }
            Action::SubscriptionCancelScan(id) => {
                let run_id = self
                    .subscriptions
                    .iter()
                    .find(|sub| sub.get("id").and_then(Value::as_str) == Some(id.as_str()))
                    .and_then(|sub| {
                        sub.get("active_run_id")
                            .or_else(|| sub.get("current_run_id"))
                            .or_else(|| sub.get("last_run_id"))
                            .and_then(Value::as_str)
                            .map(ToOwned::to_owned)
                    })
                    .or_else(|| {
                        if self.subscription_runs_for.as_deref() == Some(id.as_str()) {
                            self.subscription_runs
                                .first()
                                .and_then(|run| run.get("id").and_then(Value::as_str))
                                .map(ToOwned::to_owned)
                        } else {
                            None
                        }
                    });
                let Some(run_id) = run_id else {
                    self.fail("当前订阅没有正在进行的扫描轮次");
                    return;
                };
                self.op(
                    Method::Post,
                    format!("/share-sync/subscriptions/{id}/cancel-scan"),
                    Some(json!({ "run_id": run_id })),
                    Op {
                        done: "已请求取消本轮扫描".into(),
                        refresh: Refresh::Subscriptions,
                    },
                );
            }
            Action::BackupAdd => {
                let mut dialog = DialogState::new(DialogKind::NewBackup, "新建备份配置");
                dialog.choices = vec!["上传备份".into(), "下载备份".into(), "双向同步".into()];
                dialog.choices3 = backup_conflict_choices("upload");
                dialog.choice3 = 0;
                dialog.text3 = "/".into();
                dialog.text4 = "30".into();
                dialog.text5 = "3000".into();
                dialog.choices2 = vec!["固定间隔".into(), "每日定时".into(), "禁用".into()];
                dialog.choices4 = vec!["不加密".into(), "启用加密".into()];
                dialog.checked = true;
                dialog.checked2 = true;
                self.dialog = Some(dialog);
            }
            Action::BackupEdit(id) => {
                if let Some(config) = self
                    .backups
                    .iter()
                    .find(|config| config.get("id").and_then(Value::as_str) == Some(id.as_str()))
                    .cloned()
                {
                    let direction = string_at(&config, "/direction");
                    let mut dialog = DialogState::new(DialogKind::EditBackup, "编辑备份配置");
                    dialog.id = id;
                    dialog.text1 = string_at(&config, "/name");
                    dialog.text2 = string_at(&config, "/local_path");
                    dialog.text3 = string_at(&config, "/remote_path");
                    dialog.text4 = direction.clone();
                    dialog.text6 = match direction.as_str() {
                        "download" => "下载备份".into(),
                        "sync" => "双向同步".into(),
                        _ => "上传备份".into(),
                    };
                    dialog.choices3 = backup_conflict_choices(&direction);
                    let current_strategy = match direction.as_str() {
                        "download" => string_at(&config, "/download_conflict_strategy"),
                        "sync" => string_at(&config, "/sync_conflict_strategy"),
                        _ => string_at(&config, "/upload_conflict_strategy"),
                    };
                    dialog.choice3 = backup_conflict_index(&direction, &current_strategy);
                    dialog.text5 = current_strategy;
                    self.dialog = Some(dialog);
                }
            }
            Action::BackupToggle(id, enabled) => {
                let command = if enabled { "enable" } else { "disable" };
                self.op(
                    Method::Post,
                    format!("/autobackup/configs/{id}/{command}"),
                    None,
                    Op {
                        done: if enabled {
                            "备份已启用".into()
                        } else {
                            "备份已禁用".into()
                        },
                        refresh: Refresh::Backups,
                    },
                );
            }
            Action::BackupTrigger(id) => self.op(
                Method::Post,
                format!("/autobackup/configs/{id}/trigger"),
                None,
                Op {
                    done: "已触发备份".into(),
                    refresh: Refresh::Backups,
                },
            ),
            Action::BackupDelete(id) => {
                self.dialog = Some(DialogState::new(
                    DialogKind::ConfirmDeleteBackup(id),
                    "删除备份配置",
                ))
            }
            Action::BackupShowTasks(id) => {
                self.selected_backup = Some(id.clone());
                self.load_backup_tasks(&id);
            }
            Action::BackupShowFiles(task_id) => self.load_backup_files(&task_id),
            Action::BackupRetryFile(task_id, file_id) => self.op(
                Method::Post,
                format!("/autobackup/tasks/{task_id}/files/{file_id}/retry"),
                None,
                Op {
                    done: "已提交失败文件重试".into(),
                    refresh: Refresh::None,
                },
            ),
            Action::BackupResetSync(id) => {
                self.dialog = Some(DialogState::new(
                    DialogKind::ConfirmResetBackupSync(id),
                    "重置同步状态",
                ));
                if let Some(dialog) = self.dialog.as_mut() {
                    dialog.text1 =
                        "重置后下次同步将重新扫描全部文件，可能产生较多传输任务。".into();
                }
            }
            Action::BackupCleanup => {
                self.dialog = Some(DialogState::new(
                    DialogKind::ConfirmBackupCleanup,
                    "清理历史记录",
                ));
                if let Some(dialog) = self.dialog.as_mut() {
                    dialog.text1 = "将删除过期的备份历史记录，保留当前配置。".into();
                }
            }
            Action::BackupTaskAction(task_id, command) => {
                let method = if command == "delete" {
                    Method::Delete
                } else {
                    Method::Post
                };
                let path = if command == "delete" {
                    format!("/autobackup/tasks/{task_id}")
                } else {
                    format!("/autobackup/tasks/{task_id}/{command}")
                };
                self.op(
                    method,
                    path,
                    None,
                    Op {
                        done: "备份任务操作已提交".into(),
                        refresh: Refresh::Backups,
                    },
                );
            }
            Action::CloudAdd => {
                let mut dialog = DialogState::new(DialogKind::CloudDownload, "添加离线下载");
                dialog.text2 = "/".into();
                dialog.text3 = self.download_target.clone();
                dialog.checked = false;
                self.dialog = Some(dialog);
            }
            Action::CloudRefresh => self.op(
                Method::Post,
                "/cloud-dl/tasks/refresh",
                None,
                Op {
                    done: "已刷新离线任务".into(),
                    refresh: Refresh::Cloud,
                },
            ),
            Action::CloudDetail(id) => self.load_cloud_detail(&id),
            Action::CloudCancel(id) => {
                let mut dialog =
                    DialogState::new(DialogKind::ConfirmCancelCloud(id), "取消离线任务");
                dialog.text1 = "确定取消该离线下载任务？".into();
                self.dialog = Some(dialog);
            }
            Action::CloudDelete(id) => {
                if let Ok(uid) = id.parse::<u64>() {
                    self.dialog = Some(DialogState::new(
                        DialogKind::ConfirmDeleteCloud(uid),
                        "删除离线任务",
                    ));
                }
            }
            Action::ShareCopy(index) => {
                if let Some(record) = self.shares.get(index) {
                    let link = if record.shortlink.starts_with("http") {
                        record.shortlink.clone()
                    } else {
                        format!(
                            "https://pan.baidu.com/s/{}",
                            record.shortlink.trim_start_matches('/')
                        )
                    };
                    if crate::native::copy_to_clipboard(&link) {
                        self.notify("分享链接已复制");
                    } else {
                        self.fail("无法写入剪贴板");
                    }
                }
            }
            Action::ShareCopyPassword(index) => {
                if let Some(record) = self.shares.get(index) {
                    self.request(
                        Tag::SharePassword(record.share_id),
                        Method::Get,
                        format!("/shares/{}", record.share_id),
                        None,
                    );
                }
            }
            Action::ShareDetail(share_id) => {
                self.request(
                    Tag::ShareDetailModal(share_id),
                    Method::Get,
                    format!("/shares/{share_id}"),
                    None,
                );
            }
            Action::ShareCancelOne(share_id) => {
                self.share_selected.clear();
                self.share_selected.insert(share_id);
                let mut dialog = DialogState::new(DialogKind::ConfirmCancelShares, "取消分享");
                dialog.text1 = "确定取消该分享链接？".into();
                self.dialog = Some(dialog);
            }
            Action::ShareToggle(index) => {
                if let Some(record) = self.shares.get(index) {
                    if !self.share_selected.insert(record.share_id) {
                        self.share_selected.remove(&record.share_id);
                    }
                }
            }
            Action::ShareToggleSelectAll => {
                if !self.shares.is_empty() && self.share_selected.len() == self.shares.len() {
                    self.share_selected.clear();
                } else {
                    self.share_selected = self.shares.iter().map(|s| s.share_id).collect();
                }
            }
            Action::ShareCancelSelected => {
                if self.share_selected.is_empty() {
                    self.fail("请先选择分享");
                    return;
                }
                let count = self.share_selected.len();
                self.dialog = Some(DialogState::new(
                    DialogKind::ConfirmCancelShares,
                    "取消分享",
                ));
                if let Some(dialog) = self.dialog.as_mut() {
                    dialog.text1 = format!("将取消 {count} 个分享链接。");
                }
            }
            Action::ShareExpire => {
                if self.share_selected.is_empty() {
                    self.fail("请先选择分享");
                    return;
                }
                let active_count = self
                    .shares
                    .iter()
                    .filter(|s| self.share_selected.contains(&s.share_id) && !s.is_dead())
                    .count();
                if active_count == 0 {
                    self.fail("所选分享均已失效或过期，无法修改有效期");
                    return;
                }
                let skipped = self.share_selected.len().saturating_sub(active_count);
                let mut dialog = DialogState::new(DialogKind::ShareExpire, "修改分享有效期");
                dialog.choices = vec![
                    "1 天".into(),
                    "3 天".into(),
                    "7 天".into(),
                    "30 天".into(),
                    "永久有效".into(),
                ];
                dialog.choice = 2; // 默认 7 天
                dialog.text3 = if skipped > 0 {
                    format!("将修改 {active_count} 条有效分享（已自动跳过 {skipped} 条失效分享）。")
                } else {
                    format!("将修改 {active_count} 条分享的有效期。")
                };
                self.dialog = Some(dialog);
            }
            Action::SharePage(delta) => {
                if delta > 0 && !self.share_has_more {
                    return;
                }
                if delta < 0 && self.share_page <= 1 {
                    return;
                }
                let next = if delta < 0 {
                    self.share_page.saturating_sub(1).max(1)
                } else {
                    self.share_page + 1
                };
                self.share_page = next;
                self.load_shares(next);
            }
            Action::SettingsSave => self.save_settings(),
            Action::SettingsResetRecommended => {
                let mut dialog =
                    DialogState::new(DialogKind::ConfirmResetRecommended, "恢复推荐配置");
                dialog.text1 = "将按当前账号会员等级恢复下载/上传推荐配置，确定继续？".into();
                self.dialog = Some(dialog);
            }
            Action::SettingsCleanupTempDirs => {
                let mut dialog =
                    DialogState::new(DialogKind::ConfirmCleanupTempDirs, "清理残留临时目录");
                dialog.text1 = "将清理网盘中遗留的分享直下临时目录，确定继续？".into();
                self.dialog = Some(dialog);
            }
            Action::SettingsPickDownloadDir => {
                if let Some(path) = crate::native::pick_folder() {
                    self.download_target = path.to_string_lossy().to_string();
                    self.notify("已选择下载目录，保存设置后生效");
                }
            }
            Action::SettingsTestProxy => {
                if self.settings.proxy == "none" {
                    self.fail("请先选择 HTTP 或 SOCKS5 代理类型");
                } else {
                    self.request(
                        Tag::ProxyTest,
                        Method::Post,
                        "/proxy/test",
                        Some(self.settings.proxy_json()),
                    );
                }
            }
            Action::SettingsTestNotify => self.request(
                Tag::NotifyTest,
                Method::Post,
                "/config/notification/test",
                Some(json!({ "config": self.settings.notification_json() })),
            ),
            Action::EncryptionRefresh => {
                self.request(Tag::Encryption, Method::Get, "/encryption/status", None)
            }
            Action::EncryptionGenerate => self.request(
                Tag::EncryptionGenerated,
                Method::Post,
                "/encryption/key/generate",
                Some(json!({ "algorithm": "AES-256-GCM" })),
            ),
            Action::EncryptionImport => {
                let mut dialog = DialogState::new(DialogKind::ImportKey, "导入加密密钥");
                dialog.choices = vec!["AES-256-GCM".into(), "ChaCha20-Poly1305".into()];
                dialog.choice = 0;
                self.dialog = Some(dialog);
            }
            Action::EncryptionExport => {
                self.request(Tag::ExportKey, Method::Get, "/encryption/key/export", None)
            }
            Action::EncryptionExportBundle => {
                let dir = if !self.download_target.trim().is_empty() {
                    PathBuf::from(&self.download_target)
                } else {
                    data_root().join("exports")
                };
                let stamp = chrono::Local::now().format("%Y%m%d_%H%M%S");
                let dest = dir.join(format!("decrypt_bundle_{stamp}.zip"));
                let id =
                    self.backend
                        .download_to_file(Method::Post, "/encryption/export-bundle", dest);
                self.pending.insert(
                    id,
                    Pending {
                        generation: self.generation,
                        tag: Tag::ExportBundle,
                        deadline: None,
                    },
                );
            }
            Action::EncryptionExportMapping => {
                self.request(
                    Tag::ExportJson {
                        label: "映射数据".into(),
                        filename: "mapping.json".into(),
                    },
                    Method::Get,
                    "/encryption/export-mapping",
                    None,
                );
            }
            Action::EncryptionExportKeys => {
                self.request(
                    Tag::ExportJson {
                        label: "密钥配置".into(),
                        filename: "encryption.json".into(),
                    },
                    Method::Get,
                    "/encryption/export-keys",
                    None,
                );
            }
            Action::EncryptionDelete => {
                self.dialog = Some(DialogState::new(
                    DialogKind::ConfirmDeleteKey,
                    "删除加密密钥",
                ));
                if let Some(dialog) = self.dialog.as_mut() {
                    dialog.text1 = "删除后现有加密文件将无法解密。仅在确认不需要时继续。".into();
                }
            }
            Action::DialogSubmit => self.submit_dialog(),
            Action::DialogClose => self.dialog = None,
            Action::DismissNotice => self.notice = None,
        }
    }

    fn poll_qr_now(&mut self) {
        if self.qr_loading || self.qr_polling || self.login_confirming {
            return;
        }
        let Some(qr) = &self.qr else {
            return;
        };
        let sign = url::form_urlencoded::byte_serialize(qr.sign.as_bytes()).collect::<String>();
        self.qr_polling = true;
        self.qr_next_poll = None;
        let query = if self.accounts.is_empty() {
            format!("/auth/qrcode/status?sign={sign}")
        } else {
            format!("/auth/qrcode/status?sign={sign}&add=true")
        };
        self.request_login(
            Tag::QrPoll {
                attempt: self.qr_attempt,
            },
            Method::Get,
            query,
            None,
        );
    }

    fn cookie_login(&mut self, add: bool) {
        let cookies = self.cookie_input.trim().to_string();
        if cookies.is_empty() {
            self.cookie_error = Some("请输入百度 Cookie".into());
            return;
        }
        if self.cookie_loading || self.login_confirming {
            return;
        }
        self.cookie_attempt = self.cookie_attempt.wrapping_add(1);
        self.cookie_loading = true;
        self.cookie_error = None;
        self.request_login(
            Tag::CookieLogin {
                add,
                attempt: self.cookie_attempt,
            },
            Method::Post,
            "/auth/cookie/login",
            Some(json!({ "cookies": cookies })),
        );
    }

    fn begin_login_confirmation(
        &mut self,
        uid: u64,
        message: impl Into<String>,
        source: LoginSource,
    ) {
        if uid == 0 {
            let error = "登录响应未返回有效 UID".to_string();
            match source {
                LoginSource::Qr => self.qr_error = Some(error),
                LoginSource::Cookie => self.cookie_error = Some(error),
            }
            return;
        }
        self.login_attempt = self.login_attempt.wrapping_add(1);
        self.login_confirming = true;
        self.qr_polling = false;
        self.qr_next_poll = None;
        self.cookie_loading = false;
        self.qr_status = "登录成功，正在确认账号信息…".into();
        self.request_login(
            Tag::LoginRefresh {
                attempt: self.login_attempt,
                uid,
                message: message.into(),
                source,
            },
            Method::Get,
            "/accounts/list",
            None,
        );
    }

    fn complete_login(&mut self, message: impl Into<String>) {
        self.login_confirming = false;
        self.qr_loading = false;
        self.qr_polling = false;
        self.qr_error = None;
        self.cookie_loading = false;
        self.cookie_error = None;
        self.qr_attempt = self.qr_attempt.wrapping_add(1);
        self.cookie_attempt = self.cookie_attempt.wrapping_add(1);
        self.qr = None;
        self.qr_image = None;
        self.qr_next_poll = None;
        self.qr_status = "登录成功".into();
        self.cookie_input.clear();
        self.notify(message);
        self.page = Page::Files;
        self.refresh_config();
        self.refresh_page();
        self.refresh_summary();
    }

    fn cancel_login_requests(&mut self) {
        self.qr_attempt = self.qr_attempt.wrapping_add(1);
        self.cookie_attempt = self.cookie_attempt.wrapping_add(1);
        self.login_attempt = self.login_attempt.wrapping_add(1);
        self.qr_loading = false;
        self.qr_polling = false;
        self.qr_error = None;
        self.qr_next_poll = None;
        self.cookie_loading = false;
        self.cookie_error = None;
        self.login_confirming = false;
    }

    fn ensure_qr_started(&mut self) {
        if should_auto_start_qr(
            self.page,
            self.qr.is_some(),
            self.qr_loading,
            self.qr_polling,
            self.qr_error.is_some(),
            self.login_confirming,
            matches!(self.sidecar, SidecarState::Ready { .. }),
        ) {
            self.on_action(Action::StartQr);
        }
    }

    fn upload_files(&mut self) {
        let files = crate::native::pick_files();
        if files.is_empty() {
            return;
        }
        self.pending_uploads = files
            .into_iter()
            .map(|path| path.to_string_lossy().to_string())
            .collect();
        self.pending_upload_is_folder = false;
        self.on_action(Action::FileUploadOptions);
    }

    fn upload_folder(&mut self) {
        let Some(folder) = crate::native::pick_local_directory() else {
            return;
        };
        self.pending_uploads = vec![folder.to_string_lossy().to_string()];
        self.pending_upload_is_folder = true;
        self.on_action(Action::FileUploadOptions);
    }

    fn submit_upload_options(&mut self, dialog: &DialogState) {
        let remote_dir = dialog.text1.trim();
        if let Err(error) = crate::models::validate_remote_dir(remote_dir) {
            self.fail(error);
            return;
        }
        if self.pending_uploads.is_empty() {
            self.fail("没有待上传的文件");
            return;
        }
        self.upload_remote = remote_dir.to_string();
        self.upload_encrypt = dialog.checked;
        let conflicts = ["smart_dedup", "auto_rename", "overwrite"];
        let conflict = conflicts
            .get(dialog.choice)
            .copied()
            .unwrap_or("smart_dedup");
        let skip_rapid = Value::Bool(dialog.checked2);
        let body = if self.pending_upload_is_folder {
            let local_folder = &self.pending_uploads[0];
            let folder_name = Path::new(local_folder)
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .filter(|name| !name.is_empty());
            let target_remote_folder = match folder_name {
                Some(name) => join_remote(remote_dir, &name),
                None => remote_dir.to_string(),
            };
            json!({
                "local_folder": local_folder,
                "remote_folder": target_remote_folder,
                "encrypt": dialog.checked,
                "conflict_strategy": conflict,
                "skip_rapid_upload": skip_rapid,
            })
        } else {
            let entries: Vec<(String, String)> = self
                .pending_uploads
                .iter()
                .map(|path| {
                    let name = Path::new(path)
                        .file_name()
                        .map(|name| name.to_string_lossy().to_string())
                        .unwrap_or_else(|| "file".into());
                    (path.clone(), join_remote(remote_dir, &name))
                })
                .collect();
            json!({
                "files": entries,
                "encrypt": dialog.checked,
                "conflict_strategy": conflict,
                "skip_rapid_upload": skip_rapid,
            })
        };
        let path = if self.pending_upload_is_folder {
            "/uploads/folder"
        } else {
            "/uploads/batch"
        };
        self.dialog = None;
        self.pending_uploads.clear();
        self.op(
            Method::Post,
            path,
            Some(body),
            Op {
                done: if self.pending_upload_is_folder {
                    "文件夹扫描已提交".into()
                } else {
                    "上传任务已创建".into()
                },
                refresh: Refresh::Tasks,
            },
        );
    }

    fn save_settings(&mut self) {
        let mut config = self.config.clone();
        if config.is_null() {
            self.fail("配置尚未加载");
            return;
        }
        set_path(
            &mut config,
            &["download", "max_global_threads"],
            json!(self.settings.download_threads.max(1)),
        );
        set_path(
            &mut config,
            &["download", "chunk_size_mb"],
            json!(self.settings.download_chunk_mb.max(1)),
        );
        set_path(
            &mut config,
            &["download", "max_concurrent_tasks"],
            json!(self.settings.download_concurrent.max(1)),
        );
        set_path(
            &mut config,
            &["upload", "max_global_threads"],
            json!(self.settings.upload_threads.max(1)),
        );
        set_path(
            &mut config,
            &["upload", "chunk_size_mb"],
            json!(self.settings.upload_chunk_mb.max(1)),
        );
        set_path(
            &mut config,
            &["upload", "max_concurrent_tasks"],
            json!(self.settings.upload_concurrent.max(1)),
        );
        set_path(
            &mut config,
            &["download", "max_retries"],
            json!(self.settings.download_max_retries.min(10)),
        );
        set_path(
            &mut config,
            &["download", "ask_each_time"],
            json!(self.settings.download_ask_each_time),
        );
        set_path(
            &mut config,
            &["upload", "max_retries"],
            json!(self.settings.upload_max_retries.min(10)),
        );
        set_path(
            &mut config,
            &["upload", "skip_hidden_files"],
            json!(self.settings.upload_skip_hidden_files),
        );
        set_path(
            &mut config,
            &["upload", "skip_rapid_upload"],
            json!(self.settings.upload_skip_rapid_upload),
        );
        set_path(
            &mut config,
            &["conflict_strategy", "default_download_strategy"],
            json!(self.settings.download_conflict),
        );
        set_path(
            &mut config,
            &["conflict_strategy", "default_upload_strategy"],
            json!(self.settings.upload_conflict),
        );
        set_path(
            &mut config,
            &["transfer", "default_behavior"],
            json!(self.settings.transfer_default_behavior),
        );
        set_path(
            &mut config,
            &["share_direct_download", "temp_dir"],
            json!(self.settings.share_temp_dir),
        );
        set_path(
            &mut config,
            &["network", "proxy"],
            self.settings.proxy_json(),
        );
        set_path(
            &mut config,
            &["notification"],
            self.settings.notification_json(),
        );
        set_path(
            &mut config,
            &["share_sync", "exclude_preset_rules"],
            json!(self.settings.exclude_preset_rules),
        );
        set_path(
            &mut config,
            &["share_sync", "exclude_regex_preset_rules"],
            json!(self.settings.exclude_regex_preset_rules),
        );
        set_path(
            &mut config,
            &["ui", "remember_netdisk_path"],
            json!(self.settings.ui_remember_path),
        );
        set_path(
            &mut config,
            &["ui", "account_quick_bar"],
            json!(self.settings.ui_quick_bar),
        );
        set_path(
            &mut config,
            &["ui", "highlight_dead_shares"],
            json!(self.settings.ui_highlight_dead_shares),
        );
        set_path(
            &mut config,
            &["ui", "disable_dead_share_actions"],
            json!(self.settings.ui_disable_dead_share_actions),
        );
        if !self.download_target.trim().is_empty() {
            set_path(
                &mut config,
                &["download", "download_dir"],
                json!(self.download_target),
            );
        }
        self.op(
            Method::Put,
            "/config",
            Some(config),
            Op {
                done: "设置已保存".into(),
                refresh: Refresh::Config,
            },
        );
    }

    fn subscription_body(&self, dialog: &DialogState) -> Result<Value, String> {
        subscription_body(dialog, &self.accounts, self.active_uid)
    }

    fn submit_dialog(&mut self) {
        let Some(dialog) = self.dialog.clone() else {
            return;
        };
        match dialog.kind.clone() {
            DialogKind::UploadOptions => self.submit_upload_options(&dialog),
            DialogKind::NewFolder => {
                let name = match crate::models::validate_name(&dialog.text1) {
                    Ok(name) => name,
                    Err(error) => {
                        self.fail(error);
                        return;
                    }
                };
                self.dialog = None;
                self.op(
                    Method::Post,
                    "/files/folder",
                    Some(json!({ "path": join_remote(&self.file_dir, name) })),
                    Op {
                        done: "目录已创建".into(),
                        refresh: Refresh::Files,
                    },
                );
            }
            DialogKind::Rename => {
                let selected = self.selected_files();
                let Some(item) = selected.first() else {
                    self.dialog = None;
                    return;
                };
                let name = match crate::models::validate_name(&dialog.text1) {
                    Ok(name) => name,
                    Err(error) => {
                        self.fail(error);
                        return;
                    }
                };
                if name == item.display_name() {
                    self.dialog = None;
                    return;
                }
                let path = item.path.clone();
                let id = item.fs_id;
                self.dialog = None;
                self.request(
                    Tag::FileOp(Op {
                        done: "重命名成功".into(),
                        refresh: Refresh::Files,
                    }),
                    Method::Post,
                    "/files/rename",
                    Some(json!({ "item": { "path": path, "newname": name, "id": id } })),
                );
            }
            DialogKind::Copy | DialogKind::Move => {
                let moving = dialog.kind == DialogKind::Move;
                let dest = dialog.text1.trim().to_string();
                if let Err(error) = crate::models::validate_remote_dir(&dest) {
                    self.fail(error);
                    return;
                }
                let items: Vec<Value> = self
                    .selected_files()
                    .into_iter()
                    .map(|item| {
                        json!({
                            "path": item.path,
                            "dest": dest,
                            "newname": item.server_filename,
                        })
                    })
                    .collect();
                self.dialog = None;
                self.request(
                    Tag::FileOp(Op {
                        done: if moving {
                            "移动成功".into()
                        } else {
                            "复制成功".into()
                        },
                        refresh: Refresh::Files,
                    }),
                    Method::Post,
                    if moving { "/files/move" } else { "/files/copy" },
                    Some(json!({ "items": items })),
                );
            }
            DialogKind::CrossCopy | DialogKind::CrossMove | DialogKind::CrossDownload => {
                let targets: Vec<u64> = other_accounts(&self.accounts, self.active_uid)
                    .into_iter()
                    .map(|account| account.uid)
                    .collect();
                let Some(target_uid) = targets.get(dialog.choice).copied() else {
                    self.fail("请选择目标账号");
                    return;
                };
                let mode = match dialog.kind {
                    DialogKind::CrossCopy => "copy",
                    DialogKind::CrossMove => "move",
                    _ => "download",
                };
                if mode == "download" {
                    if dialog.text1.trim().is_empty() {
                        self.fail("本地下载目录不能为空");
                        return;
                    }
                } else if let Err(error) = crate::models::validate_remote_dir(&dialog.text1) {
                    self.fail(error);
                    return;
                }
                let mut body = json!({
                    "target_uid": target_uid,
                    "paths": self.selected_file_paths(),
                    "mode": mode,
                });
                if mode == "download" {
                    body["local_download_path"] = json!(dialog.text1);
                } else {
                    body["target_dir"] = json!(dialog.text1);
                }
                self.dialog = None;
                self.op(
                    Method::Post,
                    "/cross-account/jobs",
                    Some(body),
                    Op {
                        done: "跨账号任务已创建".into(),
                        refresh: Refresh::Tasks,
                    },
                );
            }
            DialogKind::Share => {
                // POST /api/v1/shares 要求 period ∈ {0(永久), 1, 7, 30}
                let periods = [0_i32, 1, 7, 30];
                let period = periods.get(dialog.choice).copied().unwrap_or(7);
                let pwd = dialog.text2.trim();
                if !pwd.is_empty()
                    && (pwd.len() != 4 || !pwd.chars().all(|c| c.is_ascii_alphanumeric()))
                {
                    self.fail("提取码必须为 4 位字母或数字");
                    return;
                }
                let mut body = json!({ "paths": self.selected_file_paths(), "period": period });
                if !pwd.is_empty() {
                    body["pwd"] = json!(pwd);
                }
                self.dialog = None;
                self.request(Tag::ShareCreated, Method::Post, "/shares", Some(body));
            }
            DialogKind::ShareExpire => {
                // POST /api/v1/shares/expire 要求 days ∈ {1, 3, 7, 30, -1(永久)}
                let days_list = [1_i32, 3, 7, 30, -1];
                let days = days_list.get(dialog.choice).copied().unwrap_or(7);
                let ids: Vec<u64> = self
                    .shares
                    .iter()
                    .filter(|s| self.share_selected.contains(&s.share_id) && !s.is_dead())
                    .map(|s| s.share_id)
                    .collect();
                if ids.is_empty() {
                    self.fail("没有可修改有效期的有效分享");
                    return;
                }
                self.dialog = None;
                self.request(
                    Tag::ShareExpireResult,
                    Method::Post,
                    "/shares/expire",
                    Some(json!({ "share_ids": ids, "days": days })),
                );
            }
            DialogKind::ShareResult => {
                let text = if dialog.text2.is_empty() {
                    dialog.text1.clone()
                } else {
                    format!(
                        "链接: {}?pwd={}\n提取码: {}",
                        dialog.text1, dialog.text2, dialog.text2
                    )
                };
                self.dialog = None;
                if crate::native::copy_to_clipboard(&text) {
                    self.notify("已复制分享链接和提取码");
                } else {
                    self.fail("无法写入剪贴板");
                }
            }
            DialogKind::UserProfile => {
                self.dialog = None;
                self.on_action(Action::Logout);
            }
            DialogKind::FilePreview => {
                let target = dialog.text2.clone();
                self.dialog = None;
                if !crate::native::open_shell_target(&target) {
                    self.fail("无法打开该链接或文件");
                }
            }
            DialogKind::Transfer => {
                let url = dialog.text1.trim();
                if url.is_empty() {
                    self.fail("请输入分享链接");
                    return;
                }
                let save_path = if dialog.text3.trim().is_empty() {
                    "/"
                } else {
                    dialog.text3.trim()
                };
                if let Err(error) = crate::models::validate_remote_dir(save_path) {
                    self.fail(error);
                    return;
                }
                let local_dir = if dialog.text4.trim().is_empty() {
                    self.download_target.clone()
                } else {
                    dialog.text4.trim().to_string()
                };
                let target_uid = self
                    .accounts
                    .get(dialog.choice)
                    .map(|a| a.uid)
                    .or(self.active_uid);
                let mut body = json!({
                    "share_url": url,
                    "save_path": save_path,
                    "auto_download": dialog.checked,
                    "local_download_path": if dialog.checked && !local_dir.is_empty() {
                        Value::String(local_dir)
                    } else {
                        Value::Null
                    },
                    "owner_uid": target_uid,
                });
                if !dialog.text2.trim().is_empty() {
                    body["password"] = json!(dialog.text2.trim());
                }
                self.dialog = None;
                self.op(
                    Method::Post,
                    "/transfers",
                    Some(body),
                    Op {
                        done: "转存任务已创建".into(),
                        refresh: Refresh::Tasks,
                    },
                );
            }
            DialogKind::ShareDirectDownload => {
                let url = dialog.text1.trim();
                if url.is_empty() {
                    self.fail("请输入分享链接");
                    return;
                }
                let local_dir = if dialog.text3.trim().is_empty() {
                    self.download_target.clone()
                } else {
                    dialog.text3.trim().to_string()
                };
                if local_dir.is_empty() {
                    self.fail("本地下载目录不能为空");
                    return;
                }
                let mut body = json!({
                    "share_url": url,
                    "save_path": "",
                    "auto_download": true,
                    "is_share_direct_download": true,
                    "local_download_path": local_dir,
                    "owner_uid": self.active_uid,
                });
                if !dialog.text2.trim().is_empty() {
                    body["password"] = json!(dialog.text2.trim());
                }
                self.dialog = None;
                self.op(
                    Method::Post,
                    "/transfers",
                    Some(body),
                    Op {
                        done: "分享直下任务已创建".into(),
                        refresh: Refresh::Tasks,
                    },
                );
            }
            DialogKind::NewSubscription => {
                let name = dialog.text1.trim();
                let url = dialog.text2.trim();
                if name.is_empty() || url.is_empty() {
                    self.fail("请填写订阅名称和分享链接");
                    return;
                }
                let body = match self.subscription_body(&dialog) {
                    Ok(body) => body,
                    Err(error) => {
                        self.fail(error);
                        return;
                    }
                };
                self.dialog = None;
                self.op(
                    Method::Post,
                    "/share-sync/subscriptions",
                    Some(body),
                    Op {
                        done: "订阅已创建".into(),
                        refresh: Refresh::Subscriptions,
                    },
                );
            }
            DialogKind::EditSubscription => {
                let id = dialog.id.as_str();
                let body = match self.subscription_body(&dialog) {
                    Ok(body) => body,
                    Err(error) => {
                        self.fail(error);
                        return;
                    }
                };
                self.dialog = None;
                self.op(
                    Method::Put,
                    format!("/share-sync/subscriptions/{id}"),
                    Some(body),
                    Op {
                        done: "订阅已保存".into(),
                        refresh: Refresh::Subscriptions,
                    },
                );
            }
            DialogKind::NewBackup => {
                let name = dialog.text1.trim();
                if name.is_empty() {
                    self.fail("请输入配置名称");
                    return;
                }
                let body = match backup_body(&dialog, true) {
                    Ok(body) => body,
                    Err(error) => {
                        self.fail(error);
                        return;
                    }
                };
                self.dialog = None;
                self.op(
                    Method::Post,
                    "/autobackup/configs",
                    Some(body),
                    Op {
                        done: "备份配置已创建".into(),
                        refresh: Refresh::Backups,
                    },
                );
            }
            DialogKind::EditBackup => {
                let id = dialog.id.clone();
                let body = match edit_backup_body(&dialog) {
                    Ok(body) => body,
                    Err(error) => {
                        self.fail(error);
                        return;
                    }
                };
                self.dialog = None;
                self.op(
                    Method::Put,
                    format!("/autobackup/configs/{id}"),
                    Some(body),
                    Op {
                        done: "备份配置已保存".into(),
                        refresh: Refresh::Backups,
                    },
                );
            }
            DialogKind::CloudDownload => {
                let url = dialog.text1.trim();
                if url.is_empty() {
                    self.fail("请输入下载链接");
                    return;
                }
                let local_dir = if dialog.text3.trim().is_empty() {
                    self.download_target.clone()
                } else {
                    dialog.text3.trim().to_string()
                };
                let body = json!({
                    "source_url": url,
                    "save_path": if dialog.text2.trim().is_empty() { "/" } else { dialog.text2.trim() },
                    "auto_download": dialog.checked,
                    "local_download_path": if dialog.checked && !local_dir.is_empty() {
                        Value::String(local_dir)
                    } else {
                        Value::Null
                    },
                    "ask_download_path": false,
                });
                self.dialog = None;
                self.op(
                    Method::Post,
                    "/cloud-dl/tasks",
                    Some(body),
                    Op {
                        done: "离线任务已添加".into(),
                        refresh: Refresh::Cloud,
                    },
                );
            }
            DialogKind::ImportKey => {
                let key = dialog.text1.trim();
                if key.is_empty() {
                    self.fail("请输入密钥");
                    return;
                }
                let algorithm = if dialog.choice == 1 {
                    "ChaCha20-Poly1305"
                } else {
                    "AES-256-GCM"
                };
                self.dialog = None;
                self.op(
                    Method::Post,
                    "/encryption/key/import",
                    Some(json!({ "key": key, "algorithm": algorithm })),
                    Op {
                        done: "密钥已导入".into(),
                        refresh: Refresh::Everything,
                    },
                );
            }
            DialogKind::ConfirmDeleteFiles => {
                let paths = self.selected_file_paths();
                self.dialog = None;
                self.op(
                    Method::Post,
                    "/files/delete",
                    Some(json!({ "paths": paths })),
                    Op {
                        done: "删除请求已完成".into(),
                        refresh: Refresh::Files,
                    },
                );
            }
            DialogKind::ConfirmDeleteLocalFiles => {
                let paths: Vec<String> = self
                    .local_entries
                    .iter()
                    .filter(|entry| self.local_selected.contains(&entry.id))
                    .map(|entry| entry.path.clone())
                    .collect();
                self.dialog = None;
                if paths.is_empty() {
                    return;
                }
                self.op(
                    Method::Post,
                    "/local-files/delete",
                    Some(json!({ "paths": paths })),
                    Op {
                        done: "本地文件已删除".into(),
                        refresh: Refresh::Everything,
                    },
                );
            }
            DialogKind::ConfirmDeleteAccount(uid) => {
                let force = dialog.checked;
                self.dialog = None;
                self.op(
                    Method::Delete,
                    format!("/accounts/{uid}?force={force}"),
                    None,
                    Op {
                        done: "账号已删除".into(),
                        refresh: Refresh::Everything,
                    },
                );
            }
            DialogKind::ConfirmCancelShares => {
                let ids: Vec<u64> = self.share_selected.iter().copied().collect();
                self.dialog = None;
                self.op(
                    Method::Post,
                    "/shares/cancel",
                    Some(json!({ "share_ids": ids })),
                    Op {
                        done: "分享已取消".into(),
                        refresh: Refresh::Shares,
                    },
                );
            }
            DialogKind::ConfirmDeleteTask(kind, id) => {
                let delete_files = dialog.checked;
                let path = match kind {
                    TaskKind::Download => format!("/downloads/{id}?delete_file={delete_files}"),
                    TaskKind::Upload => format!("/uploads/{id}"),
                    TaskKind::Transfer => format!("/transfers/{id}"),
                    TaskKind::Folder => {
                        format!("/downloads/folder/{id}?delete_files={delete_files}")
                    }
                };
                self.dialog = None;
                self.op(
                    Method::Delete,
                    path,
                    None,
                    Op {
                        done: "任务已删除".into(),
                        refresh: Refresh::Tasks,
                    },
                );
            }
            DialogKind::ConfirmCancelTransfer(id) => {
                self.dialog = None;
                self.op(
                    Method::Post,
                    format!("/transfers/{id}/cancel"),
                    None,
                    Op {
                        done: "已请求取消转存".into(),
                        refresh: Refresh::Tasks,
                    },
                );
            }
            DialogKind::ConfirmCancelCloud(id) => {
                self.dialog = None;
                self.op(
                    Method::Post,
                    format!("/cloud-dl/tasks/{id}/cancel"),
                    None,
                    Op {
                        done: "已取消离线任务".into(),
                        refresh: Refresh::Cloud,
                    },
                );
            }
            DialogKind::ConfirmClearFailed(kind) => {
                self.dialog = None;
                let uid_query = self
                    .active_uid
                    .map(|uid| format!("?uid={uid}"))
                    .unwrap_or_default();
                match kind {
                    TaskKind::Download | TaskKind::Folder => self.op(
                        Method::Delete,
                        format!("/downloads/clear/failed{uid_query}"),
                        None,
                        Op {
                            done: "已清除失败的下载任务".into(),
                            refresh: Refresh::Tasks,
                        },
                    ),
                    TaskKind::Upload => self.op(
                        Method::Post,
                        format!("/uploads/clear/failed{uid_query}"),
                        None,
                        Op {
                            done: "已清除失败的上传任务".into(),
                            refresh: Refresh::Tasks,
                        },
                    ),
                    TaskKind::Transfer => {
                        let ids: Vec<String> = self
                            .transfers
                            .iter()
                            .filter(|t| is_failed_status(&t.status))
                            .map(|t| t.id.clone())
                            .collect();
                        if ids.is_empty() {
                            self.notify("没有可清除的失败转存任务");
                        } else {
                            for id in ids {
                                self.op(
                                    Method::Delete,
                                    format!("/transfers/{id}"),
                                    None,
                                    Op {
                                        done: "已清除失败的转存任务".into(),
                                        refresh: Refresh::Tasks,
                                    },
                                );
                            }
                        }
                    }
                }
            }
            DialogKind::ConfirmClearCompleted(kind) => {
                self.dialog = None;
                let uid_query = self
                    .active_uid
                    .map(|uid| format!("?uid={uid}"))
                    .unwrap_or_default();
                match kind {
                    TaskKind::Download | TaskKind::Folder => self.op(
                        Method::Delete,
                        format!("/downloads/clear/completed{uid_query}"),
                        None,
                        Op {
                            done: "已清除已完成的下载任务".into(),
                            refresh: Refresh::Tasks,
                        },
                    ),
                    TaskKind::Upload => self.op(
                        Method::Post,
                        format!("/uploads/clear/completed{uid_query}"),
                        None,
                        Op {
                            done: "已清除已完成的上传任务".into(),
                            refresh: Refresh::Tasks,
                        },
                    ),
                    TaskKind::Transfer => {
                        let ids: Vec<String> = self
                            .transfers
                            .iter()
                            .filter(|t| is_completed_status(&t.status))
                            .map(|t| t.id.clone())
                            .collect();
                        if ids.is_empty() {
                            self.notify("没有可清除的已完成转存任务");
                        } else {
                            for id in ids {
                                self.op(
                                    Method::Delete,
                                    format!("/transfers/{id}"),
                                    None,
                                    Op {
                                        done: "已清除已完成的转存任务".into(),
                                        refresh: Refresh::Tasks,
                                    },
                                );
                            }
                        }
                    }
                }
            }
            DialogKind::ConfirmResetRecommended => {
                self.dialog = None;
                self.op(
                    Method::Post,
                    "/config/reset",
                    Some(json!({})),
                    Op {
                        done: "已恢复推荐配置".into(),
                        refresh: Refresh::Config,
                    },
                );
            }
            DialogKind::ConfirmCleanupTempDirs => {
                self.dialog = None;
                self.op(
                    Method::Post,
                    "/transfers/cleanup",
                    Some(json!({})),
                    Op {
                        done: "已清理残留临时目录".into(),
                        refresh: Refresh::None,
                    },
                );
            }
            DialogKind::ConfirmLogout => {
                self.dialog = None;
                self.op(
                    Method::Post,
                    "/auth/logout",
                    Some(json!({})),
                    Op {
                        done: "已退出当前账号".into(),
                        refresh: Refresh::Everything,
                    },
                );
            }
            DialogKind::ConfirmDeleteSubscription(id) => {
                self.dialog = None;
                self.op(
                    Method::Delete,
                    format!("/share-sync/subscriptions/{id}"),
                    None,
                    Op {
                        done: "订阅已删除".into(),
                        refresh: Refresh::Subscriptions,
                    },
                );
            }
            DialogKind::ConfirmDeleteBackup(id) => {
                self.dialog = None;
                self.op(
                    Method::Delete,
                    format!("/autobackup/configs/{id}"),
                    None,
                    Op {
                        done: "备份配置已删除".into(),
                        refresh: Refresh::Backups,
                    },
                );
            }
            DialogKind::ConfirmResetBackupSync(id) => {
                self.dialog = None;
                self.op(
                    Method::Post,
                    format!("/autobackup/configs/{id}/sync-state/reset"),
                    None,
                    Op {
                        done: "同步状态已重置".into(),
                        refresh: Refresh::Backups,
                    },
                );
            }
            DialogKind::ConfirmBackupCleanup => {
                self.dialog = None;
                self.op(
                    Method::Post,
                    "/autobackup/cleanup",
                    Some(json!({})),
                    Op {
                        done: "历史记录已清理".into(),
                        refresh: Refresh::None,
                    },
                );
            }
            DialogKind::ConfirmDeleteCloud(id) => {
                self.dialog = None;
                self.op(
                    Method::Delete,
                    format!("/cloud-dl/tasks/{id}"),
                    None,
                    Op {
                        done: "离线任务已删除".into(),
                        refresh: Refresh::Cloud,
                    },
                );
            }
            DialogKind::ConfirmDeleteKey => {
                self.dialog = None;
                self.op(
                    Method::Delete,
                    "/encryption/key",
                    None,
                    Op {
                        done: "加密密钥已删除".into(),
                        refresh: Refresh::Everything,
                    },
                );
            }
        }
    }
}

impl Component for Root {
    type Input = ();
    type Message = Message;

    fn create(_input: &(), context: &ComponentContext<Self>) -> Self {
        let data_root = data_root();
        let _ = std::fs::create_dir_all(data_root.join("logs"));
        let executable = sidecar_path();
        let backend = BackendClient::start(executable, data_root);
        let mut root = Self {
            backend,
            poll_timer: None,
            sidecar: SidecarState::Starting,
            startup_error: None,
            page: Page::Login,
            generation: 1,
            pending: HashMap::new(),
            accounts: Vec::new(),
            active_uid: None,
            readonly: false,
            summary: TasksSummary::default(),
            config: Value::Null,
            settings: crate::models::SettingsForm::default(),
            encryption: Value::Null,
            budget: Value::Null,
            backup_status: Value::Null,
            watch_capability: Value::Null,
            proxy_status: Value::Null,
            remembered_dirs: HashMap::new(),
            socket_connected: false,
            socket_dirty: false,
            notice: None,
            qr_loading: false,
            qr_polling: false,
            qr_error: None,
            qr_attempt: 0,
            cookie_loading: false,
            cookie_error: None,
            cookie_attempt: 0,
            login_attempt: 0,
            login_confirming: false,
            cookie_input: String::new(),
            qr: None,
            qr_image: None,
            qr_status: "可使用百度 App 扫码登录".into(),
            qr_next_poll: None,
            file_dir: "/".into(),
            file_page: 1,
            file_search: String::new(),
            file_searching: false,
            files: Vec::new(),
            file_selected: HashSet::new(),
            file_total: 0,
            file_has_more: false,
            file_sort: "name".into(),
            file_desc: false,
            file_loading: false,
            file_error: None,
            local_root: String::new(),
            local_path: String::new(),
            local_page_num: 0,
            local_sort: "name".into(),
            local_desc: false,
            local_entries: Vec::new(),
            local_selected: HashSet::new(),
            local_loading: false,
            local_error: None,
            local_has_more: false,
            download_target: String::new(),
            upload_remote: String::new(),
            upload_encrypt: false,
            pending_uploads: Vec::new(),
            pending_upload_is_folder: false,
            downloads: Vec::new(),
            uploads: Vec::new(),
            transfers: Vec::new(),
            task_filter: TaskFilter::All,
            task_sort: "status".into(),
            task_desc: false,
            tasks_error: None,
            subscriptions: Vec::new(),
            subscription_runs: Vec::new(),
            subscription_runs_for: None,
            subscription_run_filter: String::new(),
            subscription_run_items: Vec::new(),
            subscription_run_items_for: None,
            backups: Vec::new(),
            backup_tasks: Vec::new(),
            selected_backup: None,
            backup_files: Vec::new(),
            backup_files_for: None,
            cloud_tasks: Vec::new(),
            cloud_detail: None,
            cloud_detail_for: None,
            shares: Vec::new(),
            share_page: 1,
            share_total: 0,
            share_count: 0,
            share_has_more: false,
            share_selected: HashSet::new(),
            dialog: None,
            task_detail: None,
            task_detail_for: None,
            poll_ticks: 0,
            last_summary: Instant::now(),
        };
        root.poll_timer = Some(context.set_timeout(Duration::from_millis(50), Message::Poll));
        root
    }

    fn update(&mut self, message: Message, context: &ComponentContext<Self>) {
        match message {
            Message::Poll => {
                self.poll_backend();
                self.poll_ticks = self.poll_ticks.wrapping_add(1);
                let next_delay = if !self.pending.is_empty() {
                    Duration::from_millis(50)
                } else {
                    Duration::from_millis(250)
                };
                self.poll_timer = Some(context.set_timeout(next_delay, Message::Poll));
            }
            Message::Action(action) => self.on_action(action),
            Message::SetText(field, text) => match field {
                Field::Cookie => self.cookie_input = text,
                Field::FileSearch => self.file_search = text,
                Field::SubscriptionRunFilter => self.subscription_run_filter = text,
                Field::Dialog1 => {
                    if let Some(dialog) = self.dialog.as_mut() {
                        if matches!(
                            dialog.kind,
                            DialogKind::Transfer | DialogKind::ShareDirectDownload
                        ) && dialog.text2.trim().is_empty()
                        {
                            if let Some(pwd) = extract_share_password(&text) {
                                dialog.text2 = pwd;
                            }
                        }
                    }
                    set_dialog_text(&mut self.dialog, 1, text);
                }
                Field::Dialog2 => set_dialog_text(&mut self.dialog, 2, text),
                Field::Dialog3 => set_dialog_text(&mut self.dialog, 3, text),
                Field::Dialog4 => set_dialog_text(&mut self.dialog, 4, text),
                Field::Dialog5 => set_dialog_text(&mut self.dialog, 5, text),
                Field::Dialog6 => set_dialog_text(&mut self.dialog, 6, text),
                Field::Dialog7 => set_dialog_text(&mut self.dialog, 7, text),
                Field::Dialog8 => set_dialog_text(&mut self.dialog, 8, text),
                Field::DownloadTarget => self.download_target = text,
                Field::DialogChoice2 | Field::DialogChoice3 | Field::DialogChoice4 => {}
                Field::DialogBool2 => {}
                Field::Setting(setting) => apply_setting_text(&mut self.settings, setting, &text),
            },
            Message::SetBool(field, value) => match field {
                Field::Setting(SettingField::DownloadAskEachTime) => {
                    self.settings.download_ask_each_time = value
                }
                Field::Setting(SettingField::UploadSkipHidden) => {
                    self.settings.upload_skip_hidden_files = value
                }
                Field::Setting(SettingField::UploadSkipRapid) => {
                    self.settings.upload_skip_rapid_upload = value
                }
                Field::Setting(SettingField::NotifyEnabled) => self.settings.notify_enabled = value,
                Field::Setting(SettingField::ProxyFallback) => {
                    self.settings.proxy_allow_fallback = value
                }
                Field::Setting(SettingField::GotifyEnabled) => self.settings.gotify_enabled = value,
                Field::Setting(SettingField::WebhookEnabled) => {
                    self.settings.webhook_enabled = value
                }
                Field::Setting(SettingField::NotifyDownload) => {
                    self.settings.notify_download = value
                }
                Field::Setting(SettingField::NotifyDownloadFailed) => {
                    self.settings.notify_download_failed = value
                }
                Field::Setting(SettingField::NotifyTransfer) => {
                    self.settings.notify_transfer = value
                }
                Field::Setting(SettingField::NotifyTransferFailed) => {
                    self.settings.notify_transfer_failed = value
                }
                Field::Setting(SettingField::NotifyShareSync) => {
                    self.settings.notify_share_sync = value
                }
                Field::Setting(SettingField::NotifyShareSyncFailed) => {
                    self.settings.notify_share_sync_failed = value
                }
                Field::Setting(SettingField::NotifyShareSyncLinkInvalid) => {
                    self.settings.notify_share_sync_link_invalid = value
                }
                Field::Setting(SettingField::NotifyAutobackup) => {
                    self.settings.notify_autobackup = value
                }
                Field::Setting(SettingField::NotifyAutobackupFailed) => {
                    self.settings.notify_autobackup_failed = value
                }
                Field::Setting(SettingField::UiRememberPath) => {
                    self.settings.ui_remember_path = value
                }
                Field::Setting(SettingField::UiQuickBar) => self.settings.ui_quick_bar = value,
                Field::Setting(SettingField::UiHighlightDead) => {
                    self.settings.ui_highlight_dead_shares = value
                }
                Field::Setting(SettingField::UiDisableDeadShareActions) => {
                    self.settings.ui_disable_dead_share_actions = value
                }
                Field::DialogBool2 => {
                    if let Some(dialog) = self.dialog.as_mut() {
                        dialog.checked2 = value;
                    }
                }
                _ => {
                    if let Some(dialog) = self.dialog.as_mut() {
                        dialog.checked = value;
                    }
                }
            },
            Message::SetChoice(field, value) => match field {
                Field::Setting(SettingField::DownloadConflict) => {
                    self.settings.download_conflict = ["overwrite", "auto_rename", "skip"]
                        .get(value)
                        .unwrap_or(&"overwrite")
                        .to_string()
                }
                Field::Setting(SettingField::UploadConflict) => {
                    self.settings.upload_conflict = ["smart_dedup", "auto_rename", "overwrite"]
                        .get(value)
                        .unwrap_or(&"smart_dedup")
                        .to_string()
                }
                Field::Setting(SettingField::TransferDefaultBehavior) => {
                    self.settings.transfer_default_behavior =
                        ["transfer_only", "transfer_and_download"]
                            .get(value)
                            .unwrap_or(&"transfer_only")
                            .to_string()
                }
                Field::Setting(SettingField::ProxyType) => {
                    self.settings.proxy = ["none", "http", "socks5"]
                        .get(value)
                        .unwrap_or(&"none")
                        .to_string()
                }
                Field::Setting(SettingField::WebhookMethod) => {
                    self.settings.webhook_method = ["POST", "PUT", "GET"]
                        .get(value)
                        .unwrap_or(&"POST")
                        .to_string()
                }
                Field::DialogChoice2 => {
                    if let Some(dialog) = self.dialog.as_mut() {
                        dialog.choice2 = value;
                    }
                }
                Field::DialogChoice3 => {
                    if let Some(dialog) = self.dialog.as_mut() {
                        dialog.choice3 = value;
                    }
                }
                Field::DialogChoice4 => {
                    if let Some(dialog) = self.dialog.as_mut() {
                        dialog.choice4 = value;
                    }
                }
                _ => {
                    if let Some(dialog) = self.dialog.as_mut() {
                        dialog.choice = value;
                        if dialog.kind == DialogKind::NewBackup {
                            let dir = match value {
                                1 => "download",
                                2 => "sync",
                                _ => "upload",
                            };
                            dialog.choices3 = backup_conflict_choices(dir);
                            dialog.choice3 = 0;
                        }
                    }
                }
            },
        }
    }

    fn view(&self, _input: &(), context: &mut ViewContext<Self>) -> View {
        let mut visuals = WindowVisuals::new()
            .backdrop(SystemBackdrop::Mica)
            .client_size(1280.0, 820.0);
        if let Some(icon) = window_icon_path() {
            visuals = visuals.icon(icon);
        }
        context.window_visuals(visuals);

        let body = if self.startup_error.is_some() || matches!(self.sidecar, SidecarState::Failed) {
            diagnostic_view(self)
        } else if self.accounts.is_empty() || self.page == Page::Login {
            ScrollView::new()
                .content(crate::pages::login_view(self, context))
                .into()
        } else {
            crate::pages::main_view(self, context)
        };

        let frame = context.window_frame("BaiduPCS-WinUI", body);
        if let Some(dialog) = &self.dialog {
            frame.content_dialog(crate::dialogs::render(self, dialog, context))
        } else {
            frame
        }
    }
}

fn set_dialog_text(dialog: &mut Option<DialogState>, slot: usize, text: String) {
    if let Some(dialog) = dialog.as_mut() {
        match slot {
            1 => dialog.text1 = text,
            2 => dialog.text2 = text,
            3 => dialog.text3 = text,
            4 => dialog.text4 = text,
            5 => dialog.text5 = text,
            6 => dialog.text6 = text,
            7 => dialog.text7 = text,
            _ => dialog.text8 = text,
        }
    }
}

fn apply_setting_text(settings: &mut crate::models::SettingsForm, field: SettingField, text: &str) {
    let number = text.trim().parse::<u64>().unwrap_or(0);
    match field {
        SettingField::DownloadThreads => settings.download_threads = number as usize,
        SettingField::DownloadChunk => settings.download_chunk_mb = number,
        SettingField::DownloadConcurrent => settings.download_concurrent = number as usize,
        SettingField::DownloadMaxRetries => settings.download_max_retries = number.min(10) as u32,
        SettingField::UploadThreads => settings.upload_threads = number as usize,
        SettingField::UploadChunk => settings.upload_chunk_mb = number,
        SettingField::UploadConcurrent => settings.upload_concurrent = number as usize,
        SettingField::UploadMaxRetries => settings.upload_max_retries = number.min(10) as u32,
        SettingField::DownloadConflict => settings.download_conflict = text.to_string(),
        SettingField::UploadConflict => settings.upload_conflict = text.to_string(),
        SettingField::TransferDefaultBehavior => {
            settings.transfer_default_behavior = text.to_string()
        }
        SettingField::ShareTempDir => settings.share_temp_dir = text.to_string(),
        SettingField::ProxyType => settings.proxy = text.to_string(),
        SettingField::ProxyHost => settings.proxy_host = text.to_string(),
        SettingField::ProxyPort => settings.proxy_port = number,
        SettingField::ProxyUsername => settings.proxy_username = text.to_string(),
        SettingField::ProxyPassword => settings.proxy_password = text.to_string(),
        SettingField::GotifyServer => settings.gotify_server_url = text.to_string(),
        SettingField::GotifyToken => settings.gotify_app_token = text.to_string(),
        SettingField::GotifyPriority => settings.gotify_priority = number.min(10),
        SettingField::WebhookUrl => settings.webhook_url = text.to_string(),
        SettingField::WebhookMethod => settings.webhook_method = text.to_string(),
        SettingField::WebhookContentType => settings.webhook_content_type = text.to_string(),
        SettingField::WebhookBodyTemplate => settings.webhook_body_template = text.to_string(),
        SettingField::WebhookTimeout => settings.webhook_timeout_secs = number.clamp(1, 60),
        SettingField::WebhookHeaders => settings.webhook_headers_text = text.to_string(),
        SettingField::NotifyFileListLimit => {
            settings.notify_share_sync_file_list_limit = number.min(50) as u32
        }
        SettingField::ExcludePresets => {
            settings.exclude_preset_rules = split_lines(text);
        }
        SettingField::ExcludeRegexPresets => {
            settings.exclude_regex_preset_rules = split_lines(text);
        }
        SettingField::DownloadAskEachTime
        | SettingField::UploadSkipHidden
        | SettingField::UploadSkipRapid
        | SettingField::ProxyFallback
        | SettingField::NotifyEnabled
        | SettingField::GotifyEnabled
        | SettingField::WebhookEnabled
        | SettingField::NotifyDownload
        | SettingField::NotifyDownloadFailed
        | SettingField::NotifyTransfer
        | SettingField::NotifyTransferFailed
        | SettingField::NotifyShareSync
        | SettingField::NotifyShareSyncFailed
        | SettingField::NotifyShareSyncLinkInvalid
        | SettingField::NotifyAutobackup
        | SettingField::NotifyAutobackupFailed
        | SettingField::UiRememberPath
        | SettingField::UiQuickBar
        | SettingField::UiHighlightDead
        | SettingField::UiDisableDeadShareActions => {}
    }
}

pub fn split_rules(text: &str) -> Vec<String> {
    text.split(['\n', ','])
        .map(str::trim)
        .filter(|rule| !rule.is_empty())
        .map(str::to_string)
        .collect()
}

pub fn data_root() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("BaiduPCS-Rust")
}

pub fn sidecar_path() -> PathBuf {
    if let Some(path) = std::env::var_os("BAIDUPCS_SIDECAR_PATH") {
        return PathBuf::from(path);
    }
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."));
    let candidates = [
        exe_dir.join("baidu-netdisk-rust.exe"),
        exe_dir.join("sidecar").join("baidu-netdisk-rust.exe"),
        exe_dir
            .join("backend")
            .join("target")
            .join("release")
            .join("baidu-netdisk-rust.exe"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("backend")
            .join("target")
            .join("release")
            .join("baidu-netdisk-rust.exe"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("backend")
            .join("target")
            .join("debug")
            .join("baidu-netdisk-rust.exe"),
    ];
    candidates
        .iter()
        .find(|path| path.is_file())
        .cloned()
        .unwrap_or_else(|| exe_dir.join("baidu-netdisk-rust.exe"))
}

fn window_icon_path() -> Option<String> {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."));
    [
        exe_dir.join("icon.ico"),
        exe_dir.join("assets").join("icon.ico"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("assets")
            .join("icon.ico"),
    ]
    .into_iter()
    .find(|path| path.is_file())
    .map(|path| path.to_string_lossy().into_owned())
}

fn parse_task_list(value: Value, kind: TaskKind) -> Result<Vec<TaskItem>, String> {
    let data = envelope_data(value)?;
    let list = data
        .as_array()
        .cloned()
        .or_else(|| data.get("tasks").and_then(Value::as_array).cloned())
        .ok_or_else(|| "任务列表格式无效".to_string())?;
    Ok(list
        .iter()
        .filter_map(|item| TaskItem::from_value(item, kind))
        .collect())
}

pub fn is_active(status: &str) -> bool {
    matches!(
        status,
        "pending"
            | "waiting"
            | "queued"
            | "downloading"
            | "uploading"
            | "scanning"
            | "transferring"
            | "checking_share"
            | "cleaning"
            | "encrypting"
            | "decrypting"
            | "checking_rapid"
            | "running"
    )
}

pub fn is_pausable(status: &str) -> bool {
    matches!(status, "downloading" | "uploading" | "scanning")
}

pub fn is_resumable(status: &str) -> bool {
    matches!(status, "paused" | "failed" | "error")
}

pub fn is_waiting_status(status: &str) -> bool {
    matches!(status, "pending" | "waiting" | "queued" | "paused")
}

pub fn is_completed_status(status: &str) -> bool {
    matches!(
        status,
        "completed" | "finished" | "success" | "transferred" | "rapid_upload_success"
    )
}

pub fn is_failed_status(status: &str) -> bool {
    matches!(
        status,
        "failed" | "error" | "transfer_failed" | "download_failed"
    )
}

pub fn join_remote(dir: &str, name: &str) -> String {
    let dir = dir.trim_end_matches('/');
    if dir.is_empty() {
        format!("/{name}")
    } else {
        format!("{dir}/{name}")
    }
}

pub fn upload_conflict_index(value: &str) -> usize {
    match value {
        "auto_rename" | "versioned" => 1,
        "overwrite" => 2,
        _ => 0,
    }
}

pub fn backup_conflict_choices(direction: &str) -> Vec<String> {
    match direction {
        "download" => vec![
            "覆盖 (overwrite)".into(),
            "跳过 (skip)".into(),
            "自动重命名 (auto_rename)".into(),
        ],
        "sync" => vec![
            "较新优先 (newer_wins)".into(),
            "本地优先 (local_wins)".into(),
            "网盘优先 (remote_wins)".into(),
            "保留双方 (keep_both)".into(),
        ],
        _ => vec![
            "智能去重 (smart_dedup)".into(),
            "自动重命名 (auto_rename)".into(),
            "覆盖 (overwrite)".into(),
        ],
    }
}

pub fn backup_conflict_index(direction: &str, value: &str) -> usize {
    match direction {
        "download" => match value {
            "skip" => 1,
            "auto_rename" => 2,
            _ => 0,
        },
        "sync" => match value {
            "local_wins" => 1,
            "remote_wins" => 2,
            "keep_both" => 3,
            _ => 0,
        },
        _ => match value {
            "auto_rename" => 1,
            "overwrite" => 2,
            _ => 0,
        },
    }
}

pub fn backup_conflict_value(direction: &str, index: usize) -> &'static str {
    match direction {
        "download" => ["overwrite", "skip", "auto_rename"]
            .get(index)
            .copied()
            .unwrap_or("overwrite"),
        "sync" => ["newer_wins", "local_wins", "remote_wins", "keep_both"]
            .get(index)
            .copied()
            .unwrap_or("newer_wins"),
        _ => ["smart_dedup", "auto_rename", "overwrite"]
            .get(index)
            .copied()
            .unwrap_or("smart_dedup"),
    }
}

pub fn string_at(value: &Value, pointer: &str) -> String {
    value
        .pointer(pointer)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

pub fn join_lines(value: Option<&Value>) -> String {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default()
}

fn subscription_body(
    dialog: &DialogState,
    accounts: &[AccountSummary],
    active_uid: Option<u64>,
) -> Result<Value, String> {
    let name = dialog.text1.trim();
    let url = dialog.text2.trim();
    if name.is_empty() || url.is_empty() {
        return Err("请填写订阅名称和分享链接".into());
    }
    let mut targets = Vec::new();
    if dialog.choice == 0 || dialog.choice == 2 {
        let remote = dialog.text5.trim();
        crate::models::validate_remote_dir(remote)?;
        let account_uid = accounts
            .get(dialog.choice3)
            .map(|account| account.uid)
            .or(active_uid)
            .unwrap_or(0);
        targets.push(json!({
            "kind": "netdisk",
            "remote_path": remote,
            "save_fs_id": 0,
            "account_uid": account_uid,
        }));
    }
    if dialog.choice == 1 || dialog.choice == 2 {
        let local = dialog.text6.trim();
        if local.is_empty() {
            return Err("本地目标路径不能为空".into());
        }
        let account_uid = accounts
            .get(dialog.choice3)
            .map(|account| account.uid)
            .or(active_uid)
            .unwrap_or(0);
        targets.push(json!({
            "kind": "local",
            "local_path": local,
            "mode": if dialog.choice == 2 { "transfer_and_download" } else { "share_direct" },
            "download_uid": account_uid,
        }));
    }
    if targets.is_empty() {
        return Err("至少需要配置一个同步目标".into());
    }
    let poll_config = match dialog.choice2 {
        1 => {
            let Some((hour, minute)) =
                dialog
                    .text4
                    .trim()
                    .split_once(':')
                    .and_then(|(hour, minute)| {
                        Some((
                            hour.trim().parse::<u32>().ok()?,
                            minute.trim().parse::<u32>().ok()?,
                        ))
                    })
            else {
                return Err("每日定时格式应为 HH:MM".into());
            };
            if hour > 23 || minute > 59 {
                return Err("每日定时格式应为 HH:MM".into());
            }
            json!({
                "enabled": true,
                "mode": "scheduled",
                "interval_secs": 1800,
                "schedule_hour": hour,
                "schedule_minute": minute,
            })
        }
        2 => {
            if dialog.text4.trim().is_empty() {
                return Err("Cron 表达式不能为空".into());
            }
            json!({
                "enabled": true,
                "mode": "cron",
                "interval_secs": 1800,
                "cron_expr": dialog.text4.trim(),
            })
        }
        3 => {
            json!({
                "enabled": false,
                "mode": "disabled",
                "interval_secs": 1800,
            })
        }
        _ => {
            let interval = crate::models::validate_interval(&dialog.text4)?;
            json!({
                "enabled": true,
                "mode": "interval",
                "interval_secs": interval,
            })
        }
    };
    let conflict = ["overwrite", "auto_rename", "skip"]
        .get(dialog.choice4)
        .copied()
        .unwrap_or("overwrite");
    let include_paths: Vec<String> = split_lines(&dialog.text7);
    let exclude_patterns: Vec<String> = split_lines(&dialog.text8);
    let mut body = json!({
        "name": name,
        "share_url": url,
        "targets": targets,
        "poll_config": poll_config,
        "conflict_strategy": conflict,
        "include_paths": include_paths,
        "exclude_patterns": exclude_patterns,
        "delete_missing": dialog.checked,
        "enabled": dialog.checked2,
        "uid": active_uid,
    });
    if !dialog.text3.trim().is_empty() {
        body["password"] = json!(dialog.text3.trim());
    } else if dialog.kind == DialogKind::EditSubscription {
        // 编辑时允许清空已有提取码
        body["password"] = Value::Null;
    }
    Ok(body)
}

fn backup_body(dialog: &DialogState, create: bool) -> Result<Value, String> {
    let name = dialog.text1.trim();
    let local_path = dialog.text2.trim();
    let remote_path = dialog.text3.trim();
    if name.is_empty() {
        return Err("请输入配置名称".into());
    }
    if local_path.is_empty() {
        return Err("本地路径不能为空".into());
    }
    crate::models::validate_remote_dir(remote_path)?;
    let direction = match dialog.choice {
        1 => "download",
        2 => "sync",
        _ => "upload",
    };
    let interval = dialog
        .text4
        .trim()
        .parse::<u32>()
        .map_err(|_| "轮询间隔必须是整数分钟".to_string())?
        .max(1);
    let debounce = dialog.text5.trim().parse::<u64>().unwrap_or(3000).max(500);
    let poll_config = json!({
        "enabled": dialog.checked2 && dialog.choice2 != 2,
        "mode": match dialog.choice2 {
            1 => "scheduled",
            2 => "disabled",
            _ => "interval",
        },
        "interval_minutes": interval,
        "schedule_hour": 3,
        "schedule_minute": 0,
    });
    let chosen_strategy = backup_conflict_value(direction, dialog.choice3);
    let mut body = json!({
        "name": name,
        "local_path": local_path,
        "remote_path": remote_path,
        "direction": direction,
        "watch_config": {
            "enabled": dialog.checked && direction != "download",
            "debounce_ms": debounce,
        },
        "poll_config": poll_config,
        "filter_config": {
            "include_extensions": split_rules(&dialog.text6),
            "exclude_extensions": split_rules(&dialog.text7),
            "exclude_directories": split_rules(&dialog.text8),
            "max_file_size": 0,
            "min_file_size": 0,
        },
        "encrypt_enabled": dialog.choice4 == 1 && direction != "sync",
    });
    match direction {
        "download" => body["download_conflict_strategy"] = json!(chosen_strategy),
        "sync" => body["sync_conflict_strategy"] = json!(chosen_strategy),
        _ => body["upload_conflict_strategy"] = json!(chosen_strategy),
    }
    if create {
        body["enabled"] = json!(true);
    }
    Ok(body)
}

fn edit_backup_body(dialog: &DialogState) -> Result<Value, String> {
    let name = dialog.text1.trim();
    if name.is_empty() {
        return Err("配置名称不能为空".into());
    }
    let direction = dialog.text4.as_str();
    let new_strategy = backup_conflict_value(direction, dialog.choice3);
    let mut body = json!({ "name": name });
    if new_strategy != dialog.text5 {
        match direction {
            "download" => body["download_conflict_strategy"] = json!(new_strategy),
            "sync" => body["sync_conflict_strategy"] = json!(new_strategy),
            _ => body["upload_conflict_strategy"] = json!(new_strategy),
        }
    }
    Ok(body)
}

pub fn remote_from_detail(detail: &str) -> Option<String> {
    detail
        .split(['\n', '→', '|'])
        .map(str::trim)
        .find(|part| part.starts_with('/') && part.len() > 1)
        .map(str::to_string)
        .or_else(|| {
            detail
                .split_whitespace()
                .find(|part| part.starts_with('/') && part.len() > 1)
                .map(|part| part.trim_matches(|c| c == ',' || c == ';').to_string())
        })
}

fn task_action_path(kind: TaskKind, id: &str, command: &str) -> Option<String> {
    match kind {
        TaskKind::Download => Some(format!("/downloads/{id}/{command}")),
        TaskKind::Upload => Some(format!("/uploads/{id}/{command}")),
        TaskKind::Folder => Some(format!("/downloads/folder/{id}/{command}")),
        TaskKind::Transfer => None,
    }
}

fn set_path(value: &mut Value, path: &[&str], new_value: Value) {
    let mut node = value;
    for key in &path[..path.len() - 1] {
        if !node.is_object() {
            *node = json!({});
        }
        node = node
            .as_object_mut()
            .expect("object")
            .entry((*key).to_string())
            .or_insert(Value::Null);
    }
    if !node.is_object() {
        *node = json!({});
    }
    node.as_object_mut()
        .expect("object")
        .insert(path[path.len() - 1].to_string(), new_value);
}

fn decode_qr_image(value: &str) -> Option<Vec<u8>> {
    use base64::Engine as _;
    let encoded = value
        .strip_prefix("data:image/png;base64,")
        .or_else(|| value.strip_prefix("data:image/jpeg;base64,"))
        .unwrap_or(value);
    base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .ok()
}

fn login_request_timeout(tag: &Tag) -> Option<Duration> {
    match tag {
        Tag::QrCreate { .. } => Some(Duration::from_secs(20)),
        Tag::QrPoll { .. } => Some(Duration::from_secs(50)),
        Tag::CookieLogin { .. } => Some(Duration::from_secs(120)),
        Tag::LoginRefresh { .. } => Some(Duration::from_secs(30)),
        _ => None,
    }
}

fn login_timeout_message(tag: &Tag) -> &'static str {
    match tag {
        Tag::QrCreate { .. } => "获取二维码超时（20 秒），请重试",
        Tag::QrPoll { .. } => "二维码状态查询超时",
        Tag::CookieLogin { .. } => "Cookie 登录超时（120 秒），请检查网络后重试",
        Tag::LoginRefresh { .. } => "登录成功后的账号刷新超时，请重试",
        _ => "请求超时",
    }
}

fn login_tag_is_current(
    tag: &Tag,
    qr_attempt: u64,
    cookie_attempt: u64,
    login_attempt: u64,
    login_confirming: bool,
) -> bool {
    match tag {
        Tag::QrCreate { attempt } | Tag::QrPoll { attempt } => {
            *attempt == qr_attempt && !login_confirming
        }
        Tag::CookieLogin { attempt, .. } => *attempt == cookie_attempt && !login_confirming,
        Tag::LoginRefresh { attempt, .. } => *attempt == login_attempt,
        _ => true,
    }
}

fn should_auto_start_qr(
    page: Page,
    has_qr: bool,
    qr_loading: bool,
    qr_polling: bool,
    has_qr_error: bool,
    login_confirming: bool,
    sidecar_ready: bool,
) -> bool {
    sidecar_ready
        && page == Page::Login
        && !has_qr
        && !qr_loading
        && !qr_polling
        && !has_qr_error
        && !login_confirming
}

fn confirm_login_account(response: &AccountsResponse, uid: u64) -> Result<(), String> {
    if uid == 0 {
        return Err("登录 UID 无效".into());
    }
    if response.active_uid != Some(uid) {
        return Err(format!(
            "活动账号 {} 与登录账号 {uid} 不一致",
            response
                .active_uid
                .map(|active| active.to_string())
                .unwrap_or_else(|| "缺失".into())
        ));
    }
    if !response.accounts.iter().any(|account| account.uid == uid) {
        return Err(format!("账号列表中没有 UID {uid}"));
    }
    Ok(())
}

fn diagnostic_view(root: &Root) -> View {
    let details = root
        .startup_error
        .clone()
        .or_else(|| match &root.sidecar {
            SidecarState::Failed => Some("Sidecar 已停止".into()),
            _ => None,
        })
        .unwrap_or_default();
    let log = data_root().join("logs").join("sidecar.log");
    Border::new()
        .padding(32.0)
        .content(
            StackPanel::new().spacing(14.0).children((
                TextBlock::new()
                    .text("后端启动失败")
                    .font_size(28.0)
                    .font_weight(FontWeight::SEMI_BOLD)
                    .foreground(ThemeBrush::SystemCritical),
                TextBlock::new()
                    .text(details)
                    .text_wrapping(TextWrapping::Wrap),
                TextBlock::new()
                    .text(format!("诊断日志：{}", log.display()))
                    .is_text_selection_enabled(true),
                TextBlock::new().text(
                    "可关闭应用后检查日志、安装目录中的 Sidecar 与数据目录权限，再重新启动。",
                ),
                Button::new().content("重试启动").on_click(move || {
                    crate::native::release_single_instance();
                    let _ = std::process::Command::new(std::env::current_exe().unwrap_or_default())
                        .spawn();
                    std::process::exit(0);
                }),
            )),
        )
        .into()
}

pub fn run() -> anyhow::Result<()> {
    if !crate::native::acquire_single_instance() {
        crate::native::activate_existing_window();
        return Ok(());
    }
    let data = data_root();
    std::fs::create_dir_all(&data)
        .with_context(|| format!("无法创建数据目录 {}", data.display()))?;
    App::run_component::<Root>(()).map_err(|error| anyhow::anyhow!("{error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn subscription_dialog() -> DialogState {
        let mut dialog = DialogState::new(DialogKind::NewSubscription, "订阅");
        dialog.text1 = "订单订阅".into();
        dialog.text2 = "https://pan.baidu.com/s/abc".into();
        dialog.text3 = "1234".into();
        dialog.text4 = "1800".into();
        dialog.text5 = "/同步".into();
        dialog.text6 = "C:\\sync".into();
        dialog.text7 = "/a\n/b\n/c".into();
        dialog.text8 = "*.tmp\nnode_modules".into();
        dialog
    }

    #[test]
    fn validates_and_builds_subscription_body() {
        let dialog = subscription_dialog();
        let body = subscription_body(&dialog, &[], Some(7)).unwrap();
        assert_eq!(body["name"], "订单订阅");
        assert_eq!(body["password"], "1234");
        assert_eq!(body["poll_config"]["interval_secs"], 1800);
        assert_eq!(body["include_paths"], json!(["/a", "/b", "/c"]));
        assert_eq!(body["exclude_patterns"], json!(["*.tmp", "node_modules"]));
        assert_eq!(body["targets"][0]["account_uid"], 7);

        let mut missing = subscription_dialog();
        missing.text1.clear();
        assert_eq!(
            subscription_body(&missing, &[], None).unwrap_err(),
            "请填写订阅名称和分享链接"
        );

        let mut daily = subscription_dialog();
        daily.choice2 = 1;
        daily.text4 = "25:00".into();
        assert_eq!(
            subscription_body(&daily, &[], None).unwrap_err(),
            "每日定时格式应为 HH:MM"
        );

        let mut cron = subscription_dialog();
        cron.choice2 = 2;
        cron.text4 = "  ".into();
        assert_eq!(
            subscription_body(&cron, &[], None).unwrap_err(),
            "Cron 表达式不能为空"
        );
    }

    #[test]
    fn validates_and_builds_backup_body() {
        let mut dialog = DialogState::new(DialogKind::NewBackup, "备份");
        dialog.text1 = "文档备份".into();
        dialog.text2 = "C:\\docs".into();
        dialog.text3 = "/备份".into();
        dialog.text4 = "30".into();
        dialog.text5 = "800".into();
        dialog.text6 = "txt, md".into();
        dialog.text7 = "tmp".into();
        dialog.text8 = "node_modules".into();
        dialog.choice = 2;
        dialog.choice2 = 1;
        dialog.choice4 = 1;
        dialog.checked = true;
        dialog.checked2 = true;
        let body = backup_body(&dialog, true).unwrap();
        assert_eq!(body["direction"], "sync");
        assert_eq!(body["watch_config"]["debounce_ms"], 800);
        assert_eq!(
            body["filter_config"]["include_extensions"],
            json!(["txt", "md"])
        );
        // 双向同步不支持加密，自动保护为 false
        assert_eq!(body["encrypt_enabled"], false);
        assert_eq!(body["enabled"], true);

        let mut invalid = dialog.clone();
        invalid.text3 = "no-slash".into();
        assert!(backup_body(&invalid, false).is_err());

        let mut bad_interval = dialog;
        bad_interval.text4 = "abc".into();
        assert_eq!(
            backup_body(&bad_interval, false).unwrap_err(),
            "轮询间隔必须是整数分钟"
        );
    }

    #[test]
    fn parses_rule_lists_and_remote_paths() {
        assert_eq!(
            split_rules(" *.tmp, node_modules\n/foo \n"),
            vec!["*.tmp", "node_modules", "/foo"]
        );
        assert_eq!(remote_from_detail("保存到 /同步/a"), Some("/同步/a".into()));
        assert_eq!(
            remote_from_detail("本地 C:\\x → /网盘/b | 完成"),
            Some("/网盘/b".into())
        );
        assert_eq!(remote_from_detail("无路径"), None);
    }

    #[test]
    fn qr_starts_immediately_on_login_page_without_waiting_for_accounts() {
        assert!(should_auto_start_qr(
            Page::Login,
            false,
            false,
            false,
            false,
            false,
            true
        ));
        assert!(!should_auto_start_qr(
            Page::Login,
            false,
            true,
            false,
            false,
            false,
            true
        ));
        assert!(!should_auto_start_qr(
            Page::Login,
            false,
            false,
            false,
            true,
            false,
            true
        ));
        assert!(!should_auto_start_qr(
            Page::Login,
            false,
            false,
            false,
            false,
            false,
            false
        ));
    }

    #[test]
    fn login_requests_have_independent_deadlines_and_stale_qr_responses_drop() {
        let qr = Tag::QrPoll { attempt: 3 };
        assert_eq!(
            login_request_timeout(&Tag::QrCreate { attempt: 3 }),
            Some(Duration::from_secs(20))
        );
        assert_eq!(login_request_timeout(&qr), Some(Duration::from_secs(50)));
        assert_eq!(
            login_request_timeout(&Tag::CookieLogin {
                add: false,
                attempt: 9
            }),
            Some(Duration::from_secs(120))
        );
        assert!(login_tag_is_current(&qr, 3, 9, 1, false));
        assert!(!login_tag_is_current(&qr, 4, 9, 1, false));
        assert!(!login_tag_is_current(&qr, 3, 9, 1, true));
        assert!(login_tag_is_current(
            &Tag::CookieLogin {
                add: false,
                attempt: 9
            },
            3,
            9,
            1,
            false
        ));
    }

    #[test]
    fn login_navigation_requires_the_expected_active_account() {
        let account = AccountSummary {
            uid: 42,
            username: "fixture".into(),
            ..AccountSummary::default()
        };
        let confirmed = AccountsResponse {
            accounts: vec![account.clone()],
            active_uid: Some(42),
        };
        assert!(confirm_login_account(&confirmed, 42).is_ok());

        let wrong_active = AccountsResponse {
            accounts: vec![account.clone()],
            active_uid: Some(7),
        };
        assert!(confirm_login_account(&wrong_active, 42).is_err());

        let missing = AccountsResponse {
            accounts: vec![],
            active_uid: Some(42),
        };
        assert!(confirm_login_account(&missing, 42).is_err());
    }

    #[test]
    fn cookie_login_response_requires_a_real_uid() {
        let valid: PublicUserInfo = serde_json::from_value(json!({
            "uid": 42,
            "username": "fixture"
        }))
        .unwrap();
        assert_eq!(valid.uid, 42);
        assert!(serde_json::from_value::<PublicUserInfo>(json!({
            "username": "fixture"
        }))
        .is_err());
        assert!(serde_json::from_value::<PublicUserInfo>(json!({
            "uid": 0,
            "username": "fixture"
        }))
        .is_ok());
        assert_eq!(
            login_timeout_message(&Tag::CookieLogin {
                add: false,
                attempt: 1
            }),
            "Cookie 登录超时（120 秒），请检查网络后重试"
        );
    }
}
