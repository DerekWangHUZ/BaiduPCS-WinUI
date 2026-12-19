use std::ffi::c_void;
use std::path::PathBuf;

use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Shell::{
    FileOpenDialog, IFileOpenDialog, IShellItemArray, FOS_ALLOWMULTISELECT, FOS_FILEMUSTEXIST,
    FOS_FORCEFILESYSTEM, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE,
};

pub fn acquire_single_instance() -> bool {
    use windows::Win32::Foundation::GetLastError;
    use windows::Win32::System::Threading::CreateMutexW;

    static mut MUTEX: Option<windows::Win32::Foundation::HANDLE> = None;
    unsafe {
        let name = HSTRING::from("Local\\BaiduPCS-Rust.Desktop.Instance");
        let Ok(handle) = CreateMutexW(None, true, &name) else {
            return true;
        };
        if GetLastError().0 == 183 {
            let _ = windows::Win32::Foundation::CloseHandle(handle);
            return false;
        }
        MUTEX = Some(handle);
    }
    true
}

pub fn activate_existing_window() {
    unsafe {
        let title = HSTRING::from("BaiduPCS-Rust");
        if let Ok(window) = FindWindowW(PCWSTR::null(), &title) {
            if !window.is_invalid() {
                let _ = ShowWindow(window, SW_RESTORE);
                let _ = SetForegroundWindow(window);
            }
        }
    }
}

pub fn copy_to_clipboard(text: &str) -> bool {
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    use windows::Win32::System::Ole::CF_UNICODETEXT;

    unsafe {
        if OpenClipboard(None).is_err() {
            return false;
        }
        let _ = EmptyClipboard();
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes = wide.len() * 2;
        let Ok(memory) = GlobalAlloc(GMEM_MOVEABLE, bytes) else {
            let _ = CloseClipboard();
            return false;
        };
        let pointer = GlobalLock(memory) as *mut u16;
        if pointer.is_null() {
            let _ = CloseClipboard();
            return false;
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), pointer, wide.len());
        let _ = GlobalUnlock(memory);
        if SetClipboardData(
            CF_UNICODETEXT.0 as u32,
            Some(windows::Win32::Foundation::HANDLE(memory.0)),
        )
        .is_err()
        {
            let _ = CloseClipboard();
            return false;
        }
        let _ = CloseClipboard();
        true
    }
}

pub fn pick_folder() -> Option<PathBuf> {
    pick_dialog(false, false).into_iter().next()
}

pub fn pick_files() -> Vec<PathBuf> {
    pick_dialog(true, false)
}

pub fn pick_local_directory() -> Option<PathBuf> {
    pick_dialog(false, true).into_iter().next()
}

fn pick_dialog(multiple: bool, folders_only: bool) -> Vec<PathBuf> {
    unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let uninitialize = hr.is_ok();
        if hr == RPC_E_CHANGED_MODE {
            return Vec::new();
        }
        let dialog: IFileOpenDialog =
            match CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER) {
                Ok(dialog) => dialog,
                Err(_) => {
                    if uninitialize {
                        CoUninitialize();
                    }
                    return Vec::new();
                }
            };
        let mut options = dialog.GetOptions().unwrap_or_default();
        options |= FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST;
        if folders_only {
            options |= FOS_PICKFOLDERS;
        } else if multiple {
            options |= FOS_FILEMUSTEXIST | FOS_ALLOWMULTISELECT;
        } else {
            options |= FOS_PICKFOLDERS;
        }
        let _ = dialog.SetOptions(options);
        let result = if dialog.Show(None).is_ok() {
            read_paths(&dialog)
        } else {
            Vec::new()
        };
        if uninitialize {
            CoUninitialize();
        }
        result
    }
}

unsafe fn read_paths(dialog: &IFileOpenDialog) -> Vec<PathBuf> {
    let Ok(items): Result<IShellItemArray, _> = dialog.GetResults() else {
        return Vec::new();
    };
    let Ok(count) = items.GetCount() else {
        return Vec::new();
    };
    let mut paths = Vec::with_capacity(count as usize);
    for index in 0..count {
        let Ok(item) = items.GetItemAt(index) else {
            continue;
        };
        let Ok(raw) = item.GetDisplayName(SIGDN_FILESYSPATH) else {
            continue;
        };
        if let Ok(text) = raw.to_string() {
            paths.push(PathBuf::from(text));
        }
        CoTaskMemFree(Some(raw.0 as *const c_void));
    }
    paths
}
