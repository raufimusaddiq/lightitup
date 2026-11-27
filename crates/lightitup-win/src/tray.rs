use std::sync::mpsc::Sender;

use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, IDI_APPLICATION, LoadIconW,
    MF_SEPARATOR, MF_STRING, SetForegroundWindow, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_NONOTIFY,
    TPM_RETURNCMD, TrackPopupMenu, WM_RBUTTONUP,
};
use windows::core::w;

use crate::WinError;
use crate::window::{MenuAction, WindowEvent};

pub const WM_APP_TRAY: u32 = 0x8000 + 41;

const TRAY_UID: u32 = 1;
const CMD_TRAY_EDIT_MODE: usize = 2001;
const CMD_TRAY_RELOAD_ALL: usize = 2002;
const CMD_TRAY_SHOWCASE: usize = 2003;
const CMD_TRAY_EXIT: usize = 2004;

/// Manages the native Windows System Tray icon (`Shell_NotifyIconW`) for `lightitup-daemon`.
pub struct TrayIcon {
    hwnd: HWND,
    active: bool,
}

impl TrayIcon {
    pub fn register(hwnd: HWND, tooltip: &str) -> Result<Self, WinError> {
        let mut tray = Self {
            hwnd,
            active: false,
        };
        tray.add_icon(tooltip)?;
        Ok(tray)
    }

    pub fn re_register(&mut self, tooltip: &str) {
        let _ = self.add_icon(tooltip);
    }

    fn add_icon(&mut self, tooltip: &str) -> Result<(), WinError> {
        // SAFETY: Standard Shell_NotifyIconW registration on the UI thread.
        unsafe {
            let mut nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.hwnd,
                uID: TRAY_UID,
                uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
                uCallbackMessage: WM_APP_TRAY,
                hIcon: LoadIconW(None, IDI_APPLICATION).unwrap_or_default(),
                ..Default::default()
            };
            let wide: Vec<u16> = tooltip.encode_utf16().take(nid.szTip.len() - 1).collect();
            nid.szTip[..wide.len()].copy_from_slice(&wide);
            if Shell_NotifyIconW(NIM_ADD, &nid).as_bool() {
                self.active = true;
            }
        }
        Ok(())
    }

    pub fn handle_message(
        &self,
        lparam_msg: u32,
        edit_mode: bool,
        events: &Sender<WindowEvent>,
    ) {
        if lparam_msg != WM_RBUTTONUP {
            return;
        }
        // SAFETY: Standard Win32 tray popup menu.
        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                return;
            };
            let edit_label = if edit_mode {
                w!("Disable Edit Mode (Alt+Drag)")
            } else {
                w!("Enable Edit Mode (Drag Widgets)")
            };
            let _ = AppendMenuW(menu, MF_STRING, CMD_TRAY_SHOWCASE, w!("Open Widget Showcase"));
            let _ = AppendMenuW(menu, MF_STRING, CMD_TRAY_EDIT_MODE, edit_label);
            let _ = AppendMenuW(menu, MF_STRING, CMD_TRAY_RELOAD_ALL, w!("Reload All Widgets"));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(menu, MF_STRING, CMD_TRAY_EXIT, w!("Exit LightItUp"));

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(self.hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_NONOTIFY | TPM_LEFTALIGN | TPM_BOTTOMALIGN,
                pt.x,
                pt.y,
                Some(0),
                self.hwnd,
                None,
            );
            let _ = DestroyMenu(menu);

            let action = match cmd.0 as usize {
                CMD_TRAY_SHOWCASE => Some(MenuAction::OpenShowcase),
                CMD_TRAY_EDIT_MODE => Some(MenuAction::ToggleEditMode),
                CMD_TRAY_RELOAD_ALL => Some(MenuAction::ReloadAll),
                CMD_TRAY_EXIT => Some(MenuAction::ExitDaemon),
                _ => None,
            };
            if let Some(action) = action {
                let _ = events.send(WindowEvent::Menu { id: None, action });
            }
        }
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        if self.active {
            // SAFETY: Removes tray icon cleanly on daemon shutdown.
            unsafe {
                let nid = NOTIFYICONDATAW {
                    cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                    hWnd: self.hwnd,
                    uID: TRAY_UID,
                    ..Default::default()
                };
                let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            }
            self.active = false;
        }
    }
}
