use std::sync::atomic::{AtomicIsize, Ordering};

use lightitup_protocol::{DesktopHostInfo, DesktopHostKind, WindowLayer};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::Shell::{DesktopWallpaper, IDesktopWallpaper};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, EVENT_SYSTEM_FOREGROUND, EnumWindows,
    FindWindowExW, GA_PARENT, GWL_EXSTYLE, GW_HWNDPREV, GetAncestor, GetClassNameW,
    GetForegroundWindow, GetShellWindow, GetWindow, GetWindowLongW, GetWindowThreadProcessId,
    HWND_BOTTOM, HWND_NOTOPMOST, HWND_TOP, HWND_TOPMOST, PostMessageW, RegisterClassExW,
    RegisterWindowMessageW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE,
    SetWindowPos, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WNDCLASSEXW, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{BOOL, PCWSTR, w};

use crate::WinError;

/// Raw HWND handles returned alongside `DesktopHostInfo`.
#[derive(Debug, Clone)]
pub struct DesktopHostHandles {
    pub info: DesktopHostInfo,
    pub host_hwnd: HWND,
    pub def_view_hwnd: HWND,
}

/// Dynamically discovers the parent HWND of `SHELLDLL_DefView` (desktop icons host).
///
/// Works seamlessly across:
/// - **Windows 11 24H2+**: `SHELLDLL_DefView` is a direct child of `Progman` (`GetShellWindow()`).
/// - **Windows 10 / Windows 11 <=23H2**: `SHELLDLL_DefView` is hosted inside an `explorer.exe` `WorkerW`.
pub fn discover_desktop_icons_host() -> DesktopHostInfo {
    discover_desktop_icons_host_handles().info
}

pub fn discover_desktop_icons_host_handles() -> DesktopHostHandles {
    // SAFETY: Standard read-only Win32 window queries.
    unsafe {
        let shell_hwnd = GetShellWindow();
        if shell_hwnd.0.is_null() {
            return not_found_handles();
        }

        // 1. Check Progman directly (Windows 11 24H2+ hierarchy).
        if let Ok(def_view) = FindWindowExW(Some(shell_hwnd), None, w!("SHELLDLL_DefView"), None)
            && !def_view.0.is_null()
        {
            return DesktopHostHandles {
                info: DesktopHostInfo {
                    kind: DesktopHostKind::Progman,
                    host_hwnd: fmt_hwnd(shell_hwnd),
                    def_view_hwnd: fmt_hwnd(def_view),
                    class_name: read_class_name(shell_hwnd),
                },
                host_hwnd: shell_hwnd,
                def_view_hwnd: def_view,
            };
        }

        // 2. Fallback: find top-level `WorkerW` owned by the same Explorer process hosting `SHELLDLL_DefView`.
        let mut shell_pid = 0u32;
        GetWindowThreadProcessId(shell_hwnd, Some(&mut shell_pid));

        let mut search = WorkerSearch {
            shell_pid,
            found_host: HWND::default(),
            found_def_view: HWND::default(),
        };
        let ptr = &mut search as *mut WorkerSearch;
        let _ = EnumWindows(Some(find_workerw_proc), LPARAM(ptr as isize));

        if !search.found_def_view.0.is_null() {
            let parent = GetAncestor(search.found_def_view, GA_PARENT);
            let host = if parent.0.is_null() {
                search.found_host
            } else {
                parent
            };
            let class_name = read_class_name(host);
            let kind = if class_name == "Progman" {
                DesktopHostKind::Progman
            } else {
                DesktopHostKind::WorkerW
            };
            return DesktopHostHandles {
                info: DesktopHostInfo {
                    kind,
                    host_hwnd: fmt_hwnd(host),
                    def_view_hwnd: fmt_hwnd(search.found_def_view),
                    class_name,
                },
                host_hwnd: host,
                def_view_hwnd: search.found_def_view,
            };
        }

        not_found_handles()
    }
}

/// Message posted to the daemon's UI wake HWND whenever `EVENT_SYSTEM_FOREGROUND` fires.
pub const WM_APP_FOREGROUND_CHANGED: u32 = 0x8000 + 42;

static FOREGROUND_NOTIFY_HWND: AtomicIsize = AtomicIsize::new(0);

unsafe extern "system" fn win_event_foreground_proc(
    _hook: HWINEVENTHOOK,
    _event: u32,
    _hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _event_thread: u32,
    _event_time: u32,
) {
    let raw = FOREGROUND_NOTIFY_HWND.load(Ordering::Relaxed);
    if raw != 0 {
        // SAFETY: Valid wake HWND owned by the STA UI thread.
        unsafe {
            let _ = PostMessageW(
                Some(HWND(raw as *mut _)),
                WM_APP_FOREGROUND_CHANGED,
                WPARAM(0),
                LPARAM(0),
            );
        }
    }
}

unsafe extern "system" fn helper_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: Standard default window procedure for invisible Z-order helper windows.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// Manages the Rainmeter-grade `Anchor` + `Helper` Z-order protocol for `desktop`-layer widgets.
///
/// Survives `Win+D` (Show Desktop) and Explorer restarts (`TaskbarCreated`) on Win10, Win11 23H2,
/// and Win11 24H2+ without reparenting into `WorkerW`.
pub struct DesktopLayerController {
    anchor_hwnd: HWND,
    helper_hwnd: HWND,
    desktop_host: DesktopHostHandles,
    foreground_hook: HWINEVENTHOOK,
    taskbar_created_msg: u32,
    show_desktop_active: bool,
}

impl DesktopLayerController {
    pub fn new(wake_hwnd: HWND) -> Result<Self, WinError> {
        // SAFETY: Executed exclusively on the Win32 STA UI thread.
        unsafe {
            let hinst = GetModuleHandleW(None)?;
            let class_name = w!("LightItUpZOrderHelper");
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(helper_wnd_proc),
                hInstance: hinst.into(),
                lpszClassName: class_name,
                ..Default::default()
            };
            let _ = RegisterClassExW(&wc);

            let ex = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            let anchor_hwnd = CreateWindowExW(
                ex,
                class_name,
                w!("LightItUpAnchor"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(hinst.into()),
                None,
            )?;
            let helper_hwnd = CreateWindowExW(
                ex,
                class_name,
                w!("LightItUpHelper"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(hinst.into()),
                None,
            )?;

            let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER;
            let _ = SetWindowPos(anchor_hwnd, Some(HWND_BOTTOM), 0, 0, 0, 0, flags);
            let _ = SetWindowPos(helper_hwnd, Some(HWND_BOTTOM), 0, 0, 0, 0, flags);

            FOREGROUND_NOTIFY_HWND.store(wake_hwnd.0 as isize, Ordering::Relaxed);
            let foreground_hook = SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                None,
                Some(win_event_foreground_proc),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            );

            let taskbar_created_msg = RegisterWindowMessageW(w!("TaskbarCreated"));

            Ok(Self {
                anchor_hwnd,
                helper_hwnd,
                desktop_host: discover_desktop_icons_host_handles(),
                foreground_hook,
                taskbar_created_msg,
                show_desktop_active: false,
            })
        }
    }

    pub fn taskbar_created_msg(&self) -> u32 {
        self.taskbar_created_msg
    }

    pub fn is_show_desktop_active(&self) -> bool {
        self.show_desktop_active
    }

    pub fn apply_window_layer(&self, hwnd: HWND, layer: WindowLayer) {
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER;
        // SAFETY: Valid top-level widget HWND on the UI thread.
        unsafe {
            match layer {
                WindowLayer::Desktop => {
                    let insert_after = if self.show_desktop_active {
                        self.helper_hwnd
                    } else {
                        HWND_BOTTOM
                    };
                    let _ = SetWindowPos(hwnd, Some(insert_after), 0, 0, 0, 0, flags);
                }
                WindowLayer::Normal => {
                    let _ = SetWindowPos(hwnd, Some(HWND_NOTOPMOST), 0, 0, 0, 0, flags);
                }
                WindowLayer::Topmost | WindowLayer::StayTopmost => {
                    let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, flags);
                }
            }
        }
    }

    /// Re-discovers `SHELLDLL_DefView` after Explorer restarts (`TaskbarCreated`).
    pub fn on_taskbar_created(&mut self, desktop_widgets: &[HWND]) {
        self.desktop_host = discover_desktop_icons_host_handles();
        self.sync_win_d_stack(desktop_widgets);
    }

    /// Checks whether `Win+D` (Show Desktop) has raised the desktop icons host and adjusts
    /// `Helper` + all `desktop`-layer widget HWNDs accordingly.
    pub fn sync_win_d_stack(&mut self, desktop_widgets: &[HWND]) {
        // SAFETY: Standard Win32 Z-order inspection & repositioning on UI thread.
        unsafe {
            let fg = GetForegroundWindow();
            let host = self.desktop_host.host_hwnd;
            let desktop_raised = if host.0.is_null() {
                false
            } else {
                fg == host || is_window_above(host, self.anchor_hwnd)
            };

            let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER;
            if desktop_raised {
                self.show_desktop_active = true;
                // Place `Helper` right behind the backmost topmost window (or HWND_TOP if none),
                // which is immediately above the raised desktop icons host.
                let insert_after = find_backmost_topmost_hwnd().unwrap_or(HWND_TOP);
                let _ = SetWindowPos(self.helper_hwnd, Some(insert_after), 0, 0, 0, 0, flags);
                let mut prev = self.helper_hwnd;
                for &w in desktop_widgets {
                    let _ = SetWindowPos(w, Some(prev), 0, 0, 0, 0, flags);
                    prev = w;
                }
            } else {
                self.show_desktop_active = false;
                let _ = SetWindowPos(self.anchor_hwnd, Some(HWND_BOTTOM), 0, 0, 0, 0, flags);
                let _ = SetWindowPos(self.helper_hwnd, Some(HWND_BOTTOM), 0, 0, 0, 0, flags);
                for &w in desktop_widgets {
                    let _ = SetWindowPos(w, Some(HWND_BOTTOM), 0, 0, 0, 0, flags);
                }
            }
        }
    }
}

impl Drop for DesktopLayerController {
    fn drop(&mut self) {
        FOREGROUND_NOTIFY_HWND.store(0, Ordering::Relaxed);
        // SAFETY: Clean up WinEvent hook and helper windows on UI thread shutdown.
        unsafe {
            if !self.foreground_hook.0.is_null() {
                let _ = UnhookWinEvent(self.foreground_hook);
            }
            if !self.helper_hwnd.0.is_null() {
                let _ = DestroyWindow(self.helper_hwnd);
            }
            if !self.anchor_hwnd.0.is_null() {
                let _ = DestroyWindow(self.anchor_hwnd);
            }
        }
    }
}

unsafe fn is_window_above(target: HWND, reference: HWND) -> bool {
    let mut cur = reference;
    let mut hops = 0usize;
    while hops < 512 {
        match unsafe { GetWindow(cur, GW_HWNDPREV) } {
            Ok(prev) if !prev.0.is_null() => {
                if prev == target {
                    return true;
                }
                cur = prev;
                hops += 1;
            }
            _ => break,
        }
    }
    false
}

unsafe fn find_backmost_topmost_hwnd() -> Option<HWND> {
    let mut last_topmost: Option<HWND> = None;
    let ptr = &mut last_topmost as *mut Option<HWND>;
    let _ = unsafe { EnumWindows(Some(find_backmost_topmost_proc), LPARAM(ptr as isize)) };
    last_topmost
}

unsafe extern "system" fn find_backmost_topmost_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let slot = unsafe { &mut *(lparam.0 as *mut Option<HWND>) };
    let ex = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32;
    if (ex & WS_EX_TOPMOST.0) != 0 {
        *slot = Some(hwnd);
        BOOL(1)
    } else {
        // Top-level windows are enumerated top-to-bottom; once we exit the topmost band, stop.
        BOOL(0)
    }
}

struct WorkerSearch {
    shell_pid: u32,
    found_host: HWND,
    found_def_view: HWND,
}

unsafe extern "system" fn find_workerw_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: `lparam` points to stack-allocated `WorkerSearch` in `discover_desktop_icons_host_handles`.
    let state = unsafe { &mut *(lparam.0 as *mut WorkerSearch) };
    let mut pid = 0u32;
    // SAFETY: Valid HWND passed by `EnumWindows`.
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if pid != state.shell_pid {
        return BOOL(1);
    }

    if read_class_name(hwnd) == "WorkerW" {
        // SAFETY: Valid top-level `WorkerW` HWND.
        if let Ok(def_view) = unsafe { FindWindowExW(Some(hwnd), None, w!("SHELLDLL_DefView"), None) }
            && !def_view.0.is_null()
        {
            state.found_host = hwnd;
            state.found_def_view = def_view;
            return BOOL(0);
        }
    }

    BOOL(1)
}

fn read_class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    // SAFETY: `buf` is a stack buffer of 128 UTF-16 code units.
    let len = unsafe { GetClassNameW(hwnd, &mut buf) };
    if len <= 0 {
        String::new()
    } else {
        String::from_utf16_lossy(&buf[..len as usize])
    }
}

fn fmt_hwnd(hwnd: HWND) -> String {
    format!("0x{:X}", hwnd.0 as usize)
}

fn not_found_handles() -> DesktopHostHandles {
    DesktopHostHandles {
        info: DesktopHostInfo {
            kind: DesktopHostKind::NotFound,
            host_hwnd: "0x0".to_string(),
            def_view_hwnd: "0x0".to_string(),
            class_name: String::new(),
        },
        host_hwnd: HWND::default(),
        def_view_hwnd: HWND::default(),
    }
}

/// Converts a UTF-8 Rust `&str` to a null-terminated UTF-16 buffer for Win32 calls.
pub(crate) fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub(crate) fn wide_ptr(buf: &[u16]) -> PCWSTR {
    PCWSTR(buf.as_ptr())
}

/// Queries the active desktop wallpaper file path via `IDesktopWallpaper` and frees its COM string.
pub fn get_desktop_wallpaper_path() -> Option<String> {
    // SAFETY: Standard Shell COM query; `GetWallpaper` string is freed via `CoTaskMemFree`.
    unsafe {
        let wp: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL).ok()?;
        let raw = wp.GetWallpaper(PCWSTR::null()).ok()?;
        if raw.0.is_null() {
            return None;
        }
        let s = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0.cast()));
        s.filter(|p| !p.trim().is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_host_discovery_is_safe_and_well_formed() {
        let info = discover_desktop_icons_host();
        assert!(info.host_hwnd.starts_with("0x"));
        assert!(info.def_view_hwnd.starts_with("0x"));
        if info.kind != DesktopHostKind::NotFound {
            assert!(!info.class_name.is_empty());
        }
    }
}
