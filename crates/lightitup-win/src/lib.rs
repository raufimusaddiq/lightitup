//! Windows-native desktop surface engine: monitor/DPI discovery,
//! dynamic `SHELLDLL_DefView` (`Progman` vs `WorkerW`) detection, and environment diagnostics.

pub mod desktop_layer;
pub mod doctor;
pub mod monitors;

pub use desktop_layer::discover_desktop_icons_host;
pub use doctor::{build_doctor_report, probe_windows_env};
pub use monitors::list_monitors;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum WinError {
    #[error("Windows API error: {0}")]
    Windows(#[from] windows::core::Error),
    #[error("desktop environment error: {0}")]
    Message(String),
}
