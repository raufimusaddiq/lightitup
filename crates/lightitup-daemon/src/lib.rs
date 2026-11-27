//! LightItUp core desktop widget daemon.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DaemonStatus {
    pub running: bool,
    pub pid: u32,
    pub pipe_name: String,
    pub active_widgets: usize,
}

impl DaemonStatus {
    pub fn standalone_probe() -> Self {
        Self {
            running: false,
            pid: std::process::id(),
            pipe_name: r"\\.\pipe\lightitup".to_string(),
            active_widgets: 0,
        }
    }
}
