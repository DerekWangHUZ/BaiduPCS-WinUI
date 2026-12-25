use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::Mutex;

use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, GlobalFree, HANDLE, RPC_E_CHANGED_MODE,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Shell::{
    FileOpenDialog, IFileOpenDialog, IShellItemArray, ShellExecuteW, FOS_ALLOWMULTISELECT,
    FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOWNORMAL,
};

static INSTANCE_MUTEX: Mutex<Option<usize>> = Mutex::new(None);

pub fn acquire_single_instance() -> bool {
    unsafe {
        let name = HSTRING::from("Local\\BaiduPCS-WinUI.Desktop.Instance");
        let Ok(handle) = CreateMutexW(None, true, &name) else {
            return true;
        };
        if GetLastError().0 == 183 {
            let _ = CloseHandle(handle);
            return false;
        }
        if let Ok(mut guard) = INSTANCE_MUTEX.lock() {
            *guard = Some(handle.0 as usize);
        }
    }
    true
}

/// Release the single-instance mutex before spawning a restarted child process.
pub fn release_single_instance() {
    if let Ok(mut guard) = INSTANCE_MUTEX.lock() {
        if let Some(raw) = guard.take() {
            unsafe {
                let _ = CloseHandle(HANDLE(raw as *mut c_void));
            }
        }
    }
}

pub fn activate_existing_window() {
    unsafe {
        let title = HSTRING::from("BaiduPCS-WinUI");
        if let Ok(window) = FindWindowW(PCWSTR::null(), &title) {
            if !window.is_invalid() {
                let _ = ShowWindow(window, SW_RESTORE);
                let _ = SetForegroundWindow(window);
            }
        }
    }
}

pub fn copy_to_clipboard(text: &str) -> bool {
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
            let _ = GlobalFree(Some(memory));
            let _ = CloseClipboard();
            return false;
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), pointer, wide.len());
        let _ = GlobalUnlock(memory);
        if SetClipboardData(CF_UNICODETEXT.0 as u32, Some(HANDLE(memory.0))).is_err() {
            let _ = GlobalFree(Some(memory));
            let _ = CloseClipboard();
            return false;
        }
        let _ = CloseClipboard();
        true
    }
}

/// Open a local file, folder, URL, or custom protocol (e.g. `potplayer://`, `vlc://`)
/// using the Windows Shell.
pub fn open_shell_target(target: &str) -> bool {
    let trimmed = target.trim();
    if trimmed.is_empty() {
        return false;
    }
    unsafe {
        let verb = HSTRING::from("open");
        let file = HSTRING::from(trimmed);
        let result = ShellExecuteW(
            None,
            &verb,
            &file,
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
        result.0 as isize > 32
    }
}

pub fn pick_folder() -> Option<PathBuf> {
    pick_dialog(false, true).into_iter().next()
}

pub fn pick_files() -> Vec<PathBuf> {
    pick_dialog(true, false)
}

pub fn pick_local_directory() -> Option<PathBuf> {
    pick_folder()
}

fn pick_dialog(multiple: bool, folders_only: bool) -> Vec<PathBuf> {
    unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let uninitialize = hr.is_ok();
        if hr == RPC_E_CHANGED_MODE {
            // Current thread is already initialized in another COM apartment (e.g. MTA);
            // spawn a dedicated STA thread so the native FileOpenDialog still works.
            return std::thread::spawn(move || pick_dialog_sta(multiple, folders_only))
                .join()
                .unwrap_or_default();
        }
        let result = pick_dialog_inner(multiple, folders_only);
        if uninitialize {
            CoUninitialize();
        }
        result
    }
}

fn pick_dialog_sta(multiple: bool, folders_only: bool) -> Vec<PathBuf> {
    unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let uninitialize = hr.is_ok();
        let result = pick_dialog_inner(multiple, folders_only);
        if uninitialize {
            CoUninitialize();
        }
        result
    }
}

unsafe fn pick_dialog_inner(multiple: bool, folders_only: bool) -> Vec<PathBuf> {
    let dialog: IFileOpenDialog =
        match CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER) {
            Ok(dialog) => dialog,
            Err(_) => return Vec::new(),
        };
    let mut options = dialog.GetOptions().unwrap_or_default();
    options |= FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST;
    if folders_only {
        options |= FOS_PICKFOLDERS;
    } else if multiple {
        options |= FOS_FILEMUSTEXIST | FOS_ALLOWMULTISELECT;
    } else {
        options |= FOS_FILEMUSTEXIST;
    }
    let _ = dialog.SetOptions(options);
    if dialog.Show(None).is_ok() {
        read_paths(&dialog)
    } else {
        Vec::new()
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
