//! LightItUp core desktop widget daemon: STA Win32 + `Windows.UI.Composition` UI thread,
//! Tokio Named Pipe JSON-RPC server, HMR file watcher, revision snapshots, `.liup` archives,
//! and state persistence.

pub mod bundle;
pub mod engine;
pub mod ipc;
pub mod policy;
pub mod showcase;
pub mod state;
pub mod ui_thread;
pub mod webhook;

/// Serializes tests that measure process-wide memory or spin up GPU/daemon state,
/// so one test's device init can't inflate another's working-set window.
#[cfg(test)]
pub(crate) static HEAVY_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub use bundle::{
    BUNDLE_FORMAT, BundleFileEntry, BundleReport, LiupBundleArchive, export_liup_bundle,
    import_liup_bundle,
};
pub use engine::{DaemonConfig, run_daemon};
pub use ipc::PipeClient;
pub use policy::SecurityPolicyMode;
pub use state::{
    DEFAULT_PIPE_NAME, DaemonPersistedState, MAX_REVISIONS_PER_WIDGET, PersistedWidget,
    WidgetRevision, default_data_dir,
};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum DaemonError {
    #[error("LightItUp daemon is already running on `{0}`")]
    AlreadyRunning(String),
    #[error("IPC error: {0}")]
    Ipc(String),
    #[error("RPC error: {0}")]
    Rpc(String),
    #[error("UI thread error: {0}")]
    Ui(String),
    #[error("runtime error: {0}")]
    Runtime(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
}
