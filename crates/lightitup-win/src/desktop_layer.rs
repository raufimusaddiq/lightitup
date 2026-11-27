use lightitup_protocol::{DesktopHostInfo, DesktopHostKind};
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, GA_PARENT, GetAncestor, GetClassNameW, GetShellWindow,
    GetWindowThreadProcessId,
};
use windows::core::{BOOL, w};

/// Dynamically discovers the parent HWND of `SHELLDLL_DefView` (desktop icons host).
///
/// Works seamlessly across:
/// - **Windows 11 24H2+**: `SHELLDLL_DefView` is a direct child of `Progman` (`GetShellWindow()`).
/// - **Windows 10 / Windows 11 <=23H2**: `SHELLDLL_DefView` is hosted inside an `explorer.exe` `WorkerW`.
pub fn discover_desktop_icons_host() -> DesktopHostInfo {
    // SAFETY: Standard read-only Win32 window queries.
    unsafe {
        let shell_hwnd = GetShellWindow();
        if shell_hwnd.0.is_null() {
            return not_found();
        }

        // 1. Check Progman directly (Windows 11 24H2+ hierarchy).
        if let Ok(def_view) = FindWindowExW(Some(shell_hwnd), None, w!("SHELLDLL_DefView"), None)
            && !def_view.0.is_null()
        {
            return DesktopHostInfo {
                kind: DesktopHostKind::Progman,
                host_hwnd: fmt_hwnd(shell_hwnd),
                def_view_hwnd: fmt_hwnd(def_view),
                class_name: read_class_name(shell_hwnd),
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
            return DesktopHostInfo {
                kind,
                host_hwnd: fmt_hwnd(host),
                def_view_hwnd: fmt_hwnd(search.found_def_view),
                class_name,
            };
        }

        not_found()
    }
}

struct WorkerSearch {
    shell_pid: u32,
    found_host: HWND,
    found_def_view: HWND,
}

unsafe extern "system" fn find_workerw_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: `lparam` points to stack-allocated `WorkerSearch` in `discover_desktop_icons_host`.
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

fn not_found() -> DesktopHostInfo {
    DesktopHostInfo {
        kind: DesktopHostKind::NotFound,
        host_hwnd: "0x0".to_string(),
        def_view_hwnd: "0x0".to_string(),
        class_name: String::new(),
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
