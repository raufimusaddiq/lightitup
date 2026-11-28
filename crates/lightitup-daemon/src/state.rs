use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use lightitup_protocol::{BackdropMode, ClickThroughMode, WindowLayer};
use serde::{Deserialize, Serialize};

use crate::policy::SecurityPolicyMode;

pub const DEFAULT_PIPE_NAME: &str = r"\\.\pipe\lightitup";
pub const MAX_REVISIONS_PER_WIDGET: usize = 20;

/// Returns the default persistent state directory (`%LOCALAPPDATA%\LightItUp`).
pub fn default_data_dir() -> PathBuf {
    if let Ok(local) = std::env::var("LOCALAPPDATA")
        && !local.trim().is_empty()
    {
        return PathBuf::from(local).join("LightItUp");
    }
    std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join(".lightitup")
}

fn default_widget_scale() -> f32 {
    1.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersistedWidget {
    pub id: String,
    pub dir: String,
    pub x: i32,
    pub y: i32,
    pub layer: WindowLayer,
    pub click_through: ClickThroughMode,
    pub backdrop: BackdropMode,
    #[serde(default = "default_widget_scale")]
    pub scale: f32,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub persisted_state: serde_json::Value,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DaemonPersistedState {
    pub version: u32,
    #[serde(default)]
    pub theme: serde_json::Map<String, serde_json::Value>,
    #[serde(default)]
    pub policy_mode: SecurityPolicyMode,
    #[serde(default)]
    pub approved_grants: BTreeMap<String, Vec<String>>,
    pub widgets: Vec<PersistedWidget>,
}

impl DaemonPersistedState {
    pub fn load(data_dir: &Path) -> Self {
        let path = data_dir.join("state.json");
        let Ok(raw) = fs::read_to_string(&path) else {
            return Self {
                version: 1,
                theme: serde_json::Map::new(),
                policy_mode: SecurityPolicyMode::default(),
                approved_grants: BTreeMap::new(),
                widgets: Vec::new(),
            };
        };
        serde_json::from_str(&raw).unwrap_or(Self {
            version: 1,
            theme: serde_json::Map::new(),
            policy_mode: SecurityPolicyMode::default(),
            approved_grants: BTreeMap::new(),
            widgets: Vec::new(),
        })
    }

    pub fn save(&self, data_dir: &Path) -> Result<(), std::io::Error> {
        fs::create_dir_all(data_dir)?;
        let path = data_dir.join("state.json");
        let tmp = data_dir.join("state.json.tmp");
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        fs::write(&tmp, json)?;
        fs::rename(&tmp, &path)?;
        Ok(())
    }
}

/// Immutable revision snapshot captured on every widget load/upsert/HMR edit for `widget.rollback`.
#[derive(Debug, Clone)]
pub struct WidgetRevision {
    pub revision: u64,
    pub saved_at_ms: i64,
    pub manifest_toml: String,
    pub entry_source: String,
    pub x: i32,
    pub y: i32,
    pub layer: WindowLayer,
    pub click_through: ClickThroughMode,
    pub backdrop: BackdropMode,
}
