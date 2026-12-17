use crate::ui::titlebar::hwnd;
use gpui::Window;
use std::ptr;
use windows_sys::{Win32::{Foundation::*, System::LibraryLoader::GetModuleHandleW, UI::{Shell::*, WindowsAndMessaging::*}}, w};

const CALLBACK: u32 = WM_APP + 121;
const SHOW_WINDOW: u32 = WM_APP + 122;
const OPEN: usize = 1;
const EXIT: usize = 2;

fn icon(window: HWND, action: u32) -> bool {
    unsafe {
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: window,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: CALLBACK,
            hIcon: LoadIconW(GetModuleHandleW(ptr::null()), ptr::without_provenance(1)),
            ..Default::default()
        };
        for (slot, unit) in data.szTip.iter_mut().zip("WinPlay".encode_utf16()) {
            *slot = unit;
        }
        Shell_NotifyIconW(action, &data) != 0
    }
}

pub fn enable(window: &Window) -> bool {
    let handle = hwnd(window);
    unsafe {
        let created = RegisterWindowMessageW(w!("TaskbarCreated"));
        if created == 0 || SetWindowSubclass(handle, Some(tray_proc), 1, created as usize) == 0 {
            return false;
        }
        if !icon(handle, NIM_ADD) {
            RemoveWindowSubclass(handle, Some(tray_proc), 1);
            return false;
        }
    }
    true
}

pub fn disable(handle: HWND) {
    unsafe { RemoveWindowSubclass(handle, Some(tray_proc), 1); }
    icon(handle, NIM_DELETE);
}

pub fn activate_existing(handle: HWND) {
    unsafe {
        if IsWindowVisible(handle) == 0 {
            PostMessageW(handle, SHOW_WINDOW, 0, 0);
        } else {
            restore(handle);
        }
    }
}

fn restore(handle: HWND) {
    unsafe {
        if IsIconic(handle) != 0 {
            ShowWindow(handle, SW_RESTORE);
        } else if IsWindowVisible(handle) == 0 {
            ShowWindow(handle, SW_SHOW);
        }
        SetForegroundWindow(handle);
    }
}

pub fn is_visible(window: &Window) -> bool {
    unsafe { IsWindowVisible(hwnd(window)) != 0 }
}

pub fn show_if_hidden(window: &Window) {
    let handle = hwnd(window);
    if !is_visible(window) || unsafe { IsIconic(handle) != 0 } {
        restore(handle);
    }
}

fn menu(handle: HWND) {
    unsafe {
        let mut cursor = POINT::default();
        if GetCursorPos(&mut cursor) == 0 {
            return;
        }
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        AppendMenuW(menu, MF_STRING, OPEN, w!("Open WinPlay"));
        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        AppendMenuW(menu, MF_STRING, EXIT, w!("Exit"));
        SetForegroundWindow(handle);
        let action = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY, cursor.x, cursor.y, 0, handle, ptr::null());
        DestroyMenu(menu);
        PostMessageW(handle, WM_NULL, 0, 0);
        match action as usize {
            OPEN => restore(handle),
            EXIT => {
                disable(handle);
                PostMessageW(handle, WM_CLOSE, 0, 0);
            }
            _ => {}
        }
    }
}

// The subclass is present only while the notification icon is available.
unsafe extern "system" fn tray_proc(handle: HWND, message: u32, wparam: WPARAM, lparam: LPARAM, _: usize, taskbar_created: usize) -> LRESULT {
    unsafe {
        if message == WM_CLOSE || (message == WM_SYSCOMMAND && wparam as u32 & 0xfff0 == SC_MINIMIZE) {
            ShowWindow(handle, SW_HIDE);
            return 0;
        }
        if message == CALLBACK && wparam == 1 {
            match lparam as u32 {
                WM_LBUTTONUP => restore(handle),
                WM_RBUTTONUP => menu(handle),
                _ => {}
            }
            return 0;
        }
        if message == SHOW_WINDOW {
            restore(handle);
            return 0;
        }
        if message == taskbar_created as u32 {
            if !icon(handle, NIM_ADD) && !icon(handle, NIM_MODIFY) {
                disable(handle);
                restore(handle);
            }
            return 0;
        }
        if message == WM_DESTROY {
            disable(handle);
        }
        DefSubclassProc(handle, message, wparam, lparam)
    }
}
