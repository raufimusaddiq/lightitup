use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{ProtocolError, SourceSpec};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WidgetManifest {
    pub id: String,
    pub name: String,
    #[serde(default = "default_version")]
    pub version: String,
    #[serde(default)]
    pub runtime: RuntimeKind,
    pub entry: String,
    #[serde(default)]
    pub groups: Vec<String>,
    #[serde(default)]
    pub window: WindowConfig,
    #[serde(default)]
    pub sources: Vec<SourceSpec>,
    #[serde(default)]
    pub actions: Vec<ActionSpec>,
    #[serde(default)]
    pub permissions: PermissionSpec,
    #[serde(default)]
    pub config_schema: BTreeMap<String, Value>,
}

impl WidgetManifest {
    /// Parses and validates a `widget.toml` document.
    pub fn from_toml_str(src: &str) -> Result<Self, ProtocolError> {
        if let Ok(raw) = toml::from_str::<toml::Table>(src) {
            if raw.contains_key("width") || raw.contains_key("height") {
                return Err(ProtocolError::InvalidManifest {
                    field: "window".into(),
                    reason: "`width` and `height` must be placed under `[window]`, not at the top level of widget.toml".into(),
                });
            }
        }
        let manifest: Self = toml::from_str(src)?;
        manifest.validate()?;
        Ok(manifest)
    }

    pub fn validate(&self) -> Result<(), ProtocolError> {
        if self.id.trim().is_empty() {
            return Err(ProtocolError::InvalidManifest {
                field: "id".into(),
                reason: "widget id cannot be empty".into(),
            });
        }
        if self.entry.trim().is_empty() {
            return Err(ProtocolError::InvalidManifest {
                field: "entry".into(),
                reason: "entry path cannot be empty".into(),
            });
        }
        if !self.window.width.is_finite() || !self.window.height.is_finite() {
            return Err(ProtocolError::InvalidManifest {
                field: "window".into(),
                reason: "window width and height must be finite".into(),
            });
        }
        if self.window.width <= 0.0 || self.window.height <= 0.0 {
            return Err(ProtocolError::InvalidManifest {
                field: "window".into(),
                reason: "window width and height must be positive".into(),
            });
        }
        Ok(())
    }
}

fn default_version() -> String {
    "0.1.0".to_string()
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum RuntimeKind {
    #[default]
    Js,
    Process,
    Declarative,
    Webview,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct WindowConfig {
    pub width: f32,
    pub height: f32,
    pub dynamic_size: bool,
    pub monitor: MonitorTarget,
    pub anchor: Anchor,
    pub self_anchor: [CoordSpec; 2],
    pub offset: [CoordSpec; 2],
    pub layer: WindowLayer,
    pub click_through: ClickThroughMode,
    pub backdrop: BackdropMode,
    pub snap_edges: bool,
    pub keep_on_screen: bool,
    pub pause_on_fullscreen: bool,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            width: 320.0,
            height: 180.0,
            dynamic_size: true,
            monitor: MonitorTarget::Name("primary".into()),
            anchor: Anchor::TopLeft,
            self_anchor: [CoordSpec::Px(0.0), CoordSpec::Px(0.0)],
            offset: [CoordSpec::Px(24.0), CoordSpec::Px(24.0)],
            layer: WindowLayer::Desktop,
            click_through: ClickThroughMode::Transparent,
            backdrop: BackdropMode::None,
            snap_edges: true,
            keep_on_screen: true,
            pause_on_fullscreen: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(untagged)]
pub enum MonitorTarget {
    Index(usize),
    Name(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum CoordSpec {
    Px(f32),
    Expr(String),
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Anchor {
    #[default]
    TopLeft,
    Top,
    TopRight,
    Left,
    Center,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum WindowLayer {
    #[default]
    Desktop,
    Normal,
    Topmost,
    StayTopmost,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ClickThroughMode {
    Never,
    Always,
    #[default]
    Transparent,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum BackdropMode {
    #[default]
    None,
    Acrylic,
    Mica,
    Frosted,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ActionSpec {
    pub id: String,
    #[serde(flatten)]
    pub kind: ActionKind,
    #[serde(default)]
    pub params: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ActionKind {
    Builtin {
        op: String,
    },
    Http {
        url: String,
        #[serde(default = "default_post")]
        method: String,
        #[serde(default)]
        headers: BTreeMap<String, String>,
        #[serde(default)]
        body: Option<Value>,
    },
    Fs {
        op: String,
        path: String,
    },
    Command {
        argv: Vec<String>,
    },
    Process,
    Emit {
        event: String,
    },
}

fn default_post() -> String {
    "POST".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(default)]
pub struct PermissionSpec {
    pub sources: Vec<String>,
    pub network: Vec<String>,
    pub fs_read: Vec<String>,
    pub fs_write: Vec<String>,
    pub shm: Vec<String>,
    pub actions: Vec<String>,
    pub command: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_full_custom_widget_manifest() {
        let toml = r##"
id = "dev-command-center"
name = "Dev Command Center"
version = "0.1.0"
runtime = "js"
entry = "src/widget.tsx"
groups = ["workspace", "dev-hud"]

[window]
width = 340
height = 200
dynamic_size = true
monitor = "primary"
anchor = "top-right"
self_anchor = ["100%", "0%"]
offset = [-24, 24]
layer = "desktop"
click_through = "transparent"
backdrop = "acrylic"
snap_edges = true
keep_on_screen = true
pause_on_fullscreen = true

[[sources]]
id = "todos"
kind = "fs"
path = "C:/Notes/today.md"
parser = "markdown-tasks"

[[sources]]
id = "ollama"
kind = "http"
url = "http://127.0.0.1:11434/api/ps"
interval_ms = 3000

[[actions]]
id = "toggle_todo"
kind = "fs"
op = "toggle_markdown_task"
path = "C:/Notes/today.md"
params = { line = "integer" }

[permissions]
sources = ["system.cpu", "todos", "ollama"]
network = ["127.0.0.1:11434"]
fs_read = ["C:/Notes/today.md"]
fs_write = ["C:/Notes/today.md"]
actions = ["toggle_todo"]
command = false

[config_schema]
accent = { type = "color", default = "#7aa2f7" }
"##;
        let parsed = WidgetManifest::from_toml_str(toml).expect("manifest should parse");
        assert_eq!(parsed.id, "dev-command-center");
        assert_eq!(parsed.sources.len(), 2);
        assert_eq!(parsed.actions.len(), 1);
        assert!(parsed.window.pause_on_fullscreen);
        assert_eq!(parsed.window.anchor, Anchor::TopRight);
    }
}
