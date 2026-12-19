// 认证模块

pub mod account_manager;
pub mod constants;
pub mod cookie_login;
pub mod qrcode;
pub mod session;
pub mod types;
pub mod user_info;

pub use account_manager::AccountManager;
pub use cookie_login::CookieLoginAuth;
pub use qrcode::QRCodeAuth;
pub use session::SessionManager;
pub use types::{
    AccountConfig, AccountDownloadConfig, AccountSummary, AccountUploadConfig, AccountsData,
    CookieLoginApiRequest, LoginRequest, LoginResponse, PublicUserInfo, QRCode, QRCodeStatus,
    QRCodeStatusResponse, Uid, UserAuth,
};
pub use user_info::parse_user_info;
