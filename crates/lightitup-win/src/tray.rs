use std::sync::mpsc::Sender;

use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconFromResourceEx, CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos,
    GetSystemMetrics, HICON, IDI_APPLICATION, IMAGE_ICON, LR_DEFAULTCOLOR, LoadIconW, LoadImageW,
    MF_SEPARATOR, MF_STRING, SM_CXSMICON, SM_CYSMICON, SetForegroundWindow, TPM_BOTTOMALIGN,
    TPM_LEFTALIGN, TPM_NONOTIFY, TPM_RETURNCMD, TrackPopupMenu, WM_RBUTTONUP,
};
use windows::core::{PCWSTR, w};

use crate::WinError;
use crate::window::{MenuAction, WindowEvent};

pub const WM_APP_TRAY: u32 = 0x8000 + 41;

const TRAY_UID: u32 = 1;
const CMD_TRAY_EDIT_MODE: usize = 2001;
const CMD_TRAY_RELOAD_ALL: usize = 2002;
const CMD_TRAY_SHOWCASE: usize = 2003;
const CMD_TRAY_EXIT: usize = 2004;

const EMBEDDED_APP_ICO: &[u8] = include_bytes!("../../../assets/lightitup.ico");

/// Selects the icon entry inside a multi-resolution `.ico` buffer that best fits `target_w` × `target_h`.
fn select_best_ico_slice(ico: &[u8], target_w: i32, target_h: i32) -> Option<&[u8]> {
    if ico.len() < 6 {
        return None;
    }
    let reserved = u16::from_le_bytes([ico[0], ico[1]]);
    let kind = u16::from_le_bytes([ico[2], ico[3]]);
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    if reserved != 0 || kind != 1 || count == 0 {
        return None;
    }
    let dir_end = 6usize.checked_add(count.checked_mul(16)?)?;
    if ico.len() < dir_end {
        return None;
    }

    let desired = target_w.max(target_h).max(16);
    let mut best: Option<((u8, i32), &[u8])> = None;
    for i in 0..count {
        let e = &ico[6 + i * 16..6 + (i + 1) * 16];
        let w = if e[0] == 0 { 256 } else { e[0] as i32 };
        let h = if e[1] == 0 { 256 } else { e[1] as i32 };
        let size = u32::from_le_bytes([e[8], e[9], e[10], e[11]]) as usize;
        let offset = u32::from_le_bytes([e[12], e[13], e[14], e[15]]) as usize;
        let Some(end) = offset.checked_add(size) else {
            continue;
        };
        let Some(slice) = ico.get(offset..end) else {
            continue;
        };
        let side = w.max(h);
        // Priority: exact match (0) -> smallest size >= desired (1) -> largest available (2)
        let key = if w == target_w && h == target_h {
            (0u8, 0)
        } else if side >= desired {
            (1u8, side - desired)
        } else {
            (2u8, desired - side)
        };
        if best.is_none_or(|(best_key, _)| key < best_key) {
            best = Some((key, slice));
        }
    }
    best.map(|(_, s)| s)
}

/// Decodes a DPI-sized `HICON` from embedded `.ico` bytes via `CreateIconFromResourceEx`.
fn create_icon_from_ico_bytes(ico: &[u8], cx: i32, cy: i32) -> Option<HICON> {
    let slice = select_best_ico_slice(ico, cx, cy)?;
    // SAFETY: `slice` points to a bounds-checked ICO frame (32-bit DIB or PNG) inside `ico`.
    let icon = unsafe { CreateIconFromResourceEx(slice, true, 0x0003_0000, cx, cy, LR_DEFAULTCOLOR) }.ok()?;
    if icon.is_invalid() { None } else { Some(icon) }
}

/// Loads the DPI-appropriate tray icon (embedded `.exe` icon resource first, then compiled-in `.ico`, then stock OS icon).
fn load_tray_icon() -> (HICON, bool) {
    // SAFETY: Standard Win32 metric & icon resource queries on the UI thread.
    unsafe {
        let cx = GetSystemMetrics(SM_CXSMICON).max(16);
        let cy = GetSystemMetrics(SM_CYSMICON).max(16);

        if let Ok(hmod) = GetModuleHandleW(None)
            && let Ok(handle) = LoadImageW(
                Some(hmod.into()),
                PCWSTR(1 as *const u16),
                IMAGE_ICON,
                cx,
                cy,
                LR_DEFAULTCOLOR,
            )
            && !handle.is_invalid()
        {
            return (HICON(handle.0), true);
        }

        if let Some(icon) = create_icon_from_ico_bytes(EMBEDDED_APP_ICO, cx, cy) {
            return (icon, true);
        }

        (LoadIconW(None, IDI_APPLICATION).unwrap_or_default(), false)
    }
}

/// Manages the native Windows System Tray icon (`Shell_NotifyIconW`) for `lightitup-daemon`.
pub struct TrayIcon {
    hwnd: HWND,
    icon: Option<HICON>,
    owns_icon: bool,
    active: bool,
}

impl TrayIcon {
    pub fn register(hwnd: HWND, tooltip: &str) -> Result<Self, WinError> {
        let mut tray = Self {
            hwnd,
            icon: None,
            owns_icon: false,
            active: false,
        };
        tray.add_icon(tooltip)?;
        Ok(tray)
    }

    pub fn re_register(&mut self, tooltip: &str) {
        let _ = self.add_icon(tooltip);
    }

    fn add_icon(&mut self, tooltip: &str) -> Result<(), WinError> {
        if self.icon.is_none() {
            let (icon, owned) = load_tray_icon();
            self.icon = Some(icon);
            self.owns_icon = owned;
        }
        // SAFETY: Standard Shell_NotifyIconW registration on the UI thread with valid `self.icon`.
        unsafe {
            let mut nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.hwnd,
                uID: TRAY_UID,
                uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
                uCallbackMessage: WM_APP_TRAY,
                hIcon: self.icon.unwrap_or_default(),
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
        if self.owns_icon
            && let Some(icon) = self.icon.take()
            && !icon.is_invalid()
        {
            // SAFETY: Owned HICON allocated by LoadImageW / CreateIconFromResourceEx.
            unsafe {
                let _ = DestroyIcon(icon);
            }
            self.owns_icon = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_tray_icon_loads_at_standard_dpi_sizes() {
        for size in [16, 24, 32] {
            let icon = create_icon_from_ico_bytes(EMBEDDED_APP_ICO, size, size)
                .unwrap_or_else(|| panic!("failed to decode embedded app icon at {size}x{size}"));
            assert!(!icon.is_invalid());
            // SAFETY: Test owns the temporary HICON returned above.
            unsafe {
                DestroyIcon(icon).expect("DestroyIcon should succeed");
            }
        }
    }
}
