//! Windows-native desktop surface engine: monitor/DPI discovery,
//! dynamic `SHELLDLL_DefView` (`Progman` vs `WorkerW`) + Helper-Window `Win+D` protocol,
//! Rainmeter-grade anchor placement, fullscreen detection, click-through `HWND`s, and System Tray.

pub mod autostart;
pub mod desktop_layer;
pub mod doctor;
pub mod fullscreen;
pub mod hotkey;
pub mod monitors;
pub mod placement;
pub mod tray;
pub mod window;

pub use autostart::{
    disable_autostart, enable_autostart, format_autostart_command, get_autostart_status,
};
pub use desktop_layer::{
    DesktopHostHandles, DesktopLayerController, WM_APP_FOREGROUND_CHANGED,
    discover_desktop_icons_host, discover_desktop_icons_host_handles, get_desktop_wallpaper_path,
};
pub use doctor::{build_doctor_report, probe_windows_env};
pub use fullscreen::is_fullscreen_active;
pub use hotkey::{HotkeyManager, RegisteredHotkey, parse_hotkey_chord};
pub use monitors::{init_dpi_awareness, list_monitors};
pub use placement::{
    clamp_to_rect, is_target_monitor_connected, resolve_coord, resolve_widget_rect,
    select_monitor, snap_rect_to_edges,
};
pub use tray::{TrayIcon, WM_APP_TRAY};
pub use window::{
    HitRect, MAX_WIDGET_SCALE, MIN_WIDGET_SCALE, MenuAction, WidgetWindow, WindowEvent,
};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum WinError {
    #[error("Windows API error: {0}")]
    Windows(#[from] windows::core::Error),
    #[error("desktop environment error: {0}")]
    Message(String),
}
