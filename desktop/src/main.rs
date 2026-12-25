#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod backend;
mod dialogs;
mod models;
mod native;
mod pages;

fn main() {
    if let Err(error) = app::run() {
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::MessageBoxW(
                None,
                &windows::core::HSTRING::from(format!("BaiduPCS-WinUI 无法启动。\n\n{error:#}")),
                &windows::core::HSTRING::from("BaiduPCS-WinUI"),
                windows::Win32::UI::WindowsAndMessaging::MB_OK
                    | windows::Win32::UI::WindowsAndMessaging::MB_ICONERROR,
            );
        }
    }
}
