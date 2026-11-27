use std::mem::size_of;

use lightitup_protocol::{MonitorInfo, Rect};
use windows::Win32::Foundation::{LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW,
};
use windows::Win32::UI::HiDpi::{
    GetDpiForMonitor, MDT_EFFECTIVE_DPI, PROCESS_PER_MONITOR_DPI_AWARE, SetProcessDpiAwareness,
};
use windows::core::BOOL;

use crate::WinError;

const MONITORINFOF_PRIMARY: u32 = 1;

/// Ensures the current process uses Per-Monitor V2/Per-Monitor DPI awareness so
/// monitor bounds and DPI metrics are reported in true physical pixels.
pub fn init_dpi_awareness() {
    // SAFETY: Setting process DPI awareness once is idempotent; ignoring E_ACCESSDENIED if already set.
    unsafe {
        let _ = SetProcessDpiAwareness(PROCESS_PER_MONITOR_DPI_AWARE);
    }
}

/// Enumerates all active Windows display monitors with bounds, work area, and effective DPI.
pub fn list_monitors() -> Result<Vec<MonitorInfo>, WinError> {
    init_dpi_awareness();
    let mut monitors: Vec<MonitorInfo> = Vec::new();
    let ptr = &mut monitors as *mut Vec<MonitorInfo>;

    // SAFETY: `ptr` lives for the entire synchronous `EnumDisplayMonitors` call on this thread.
    unsafe {
        EnumDisplayMonitors(
            None,
            None,
            Some(enum_monitor_proc),
            LPARAM(ptr as isize),
        )
        .ok()?;
    }

    for (idx, m) in monitors.iter_mut().enumerate() {
        m.index = idx;
    }

    Ok(monitors)
}

unsafe extern "system" fn enum_monitor_proc(
    hmonitor: HMONITOR,
    _hdc: HDC,
    _lprc: *mut RECT,
    dw_data: LPARAM,
) -> BOOL {
    // SAFETY: `dw_data` was created from a valid `&mut Vec<MonitorInfo>` in `list_monitors`.
    let list = unsafe { &mut *(dw_data.0 as *mut Vec<MonitorInfo>) };

    let mut info = MONITORINFOEXW {
        monitorInfo: MONITORINFO {
            cbSize: size_of::<MONITORINFOEXW>() as u32,
            ..Default::default()
        },
        szDevice: [0; 32],
    };

    // SAFETY: `info.monitorInfo.cbSize` is initialized to `size_of::<MONITORINFOEXW>()`.
    let ok = unsafe {
        GetMonitorInfoW(
            hmonitor,
            (&mut info as *mut MONITORINFOEXW).cast::<MONITORINFO>(),
        )
    };
    if !ok.as_bool() {
        return BOOL(1);
    }

    let mut dpi_x = 96u32;
    let mut dpi_y = 96u32;
    // SAFETY: Valid `HMONITOR` passed by `EnumDisplayMonitors`.
    unsafe {
        let _ = GetDpiForMonitor(hmonitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y);
    }

    let dev_len = info
        .szDevice
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(info.szDevice.len());
    let device_name = String::from_utf16_lossy(&info.szDevice[..dev_len]);

    let rc = info.monitorInfo.rcMonitor;
    let wa = info.monitorInfo.rcWork;

    list.push(MonitorInfo {
        index: list.len(),
        id: device_name.clone(),
        name: device_name,
        is_primary: (info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY) != 0,
        bounds: Rect {
            x: rc.left,
            y: rc.top,
            width: rc.right - rc.left,
            height: rc.bottom - rc.top,
        },
        work_area: Rect {
            x: wa.left,
            y: wa.top,
            width: wa.right - wa.left,
            height: wa.bottom - wa.top,
        },
        dpi_x,
        dpi_y,
        scale_factor: dpi_x as f32 / 96.0,
    });

    BOOL(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enumerates_at_least_one_monitor_with_valid_dpi() {
        let monitors = list_monitors().expect("monitor enumeration should succeed");
        assert!(!monitors.is_empty(), "expected at least one display monitor");
        for m in &monitors {
            assert!(m.bounds.width > 0);
            assert!(m.bounds.height > 0);
            assert!(m.dpi_x >= 96);
            assert!(m.scale_factor >= 1.0);
        }
        assert!(
            monitors.iter().any(|m| m.is_primary),
            "expected a primary monitor"
        );
    }
}
