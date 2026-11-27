use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    Anchor, BackdropMode, ClickThroughMode, LayoutTreeReport, MonitorTarget, WidgetNode,
    WindowLayer,
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MonitorInfo {
    pub index: usize,
    pub id: String,
    pub name: String,
    pub is_primary: bool,
    pub bounds: Rect,
    pub work_area: Rect,
    pub dpi_x: u32,
    pub dpi_y: u32,
    pub scale_factor: f32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DesktopHostKind {
    Progman,
    WorkerW,
    NotFound,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DesktopHostInfo {
    pub kind: DesktopHostKind,
    pub host_hwnd: String,
    pub def_view_hwnd: String,
    pub class_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GpuCheckReport {
    pub ready: bool,
    pub driver_kind: String,
    pub adapter_name: Option<String>,
    pub d2d_ready: bool,
    pub dwrite_ready: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DoctorReport {
    pub platform: String,
    pub desktop_host: DesktopHostInfo,
    pub monitors: Vec<MonitorInfo>,
    pub gpu: GpuCheckReport,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RpcRequest {
    pub id: u64,
    pub method: String,
    #[serde(default)]
    pub params: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RpcResponse {
    pub id: u64,
    pub ok: bool,
    #[serde(default)]
    pub result: Option<Value>,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ProcessHostMsg {
    Init {
        widget_id: String,
        config: Value,
        bounds: Rect,
    },
    Source {
        topic: String,
        data: Value,
    },
    Event {
        name: String,
        target: Option<String>,
        payload: Value,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ProcessWidgetMsg {
    Render {
        tree: WidgetNode,
    },
    #[serde(rename = "state.patch")]
    StatePatch {
        patch: Value,
    },
    #[serde(rename = "action.call")]
    ActionCall {
        action: String,
        args: Value,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DaemonStatusReport {
    pub running: bool,
    pub pid: u32,
    pub pipe_name: String,
    pub uptime_ms: u64,
    pub active_widgets: usize,
    pub edit_mode: bool,
    pub fullscreen_paused: bool,
    pub memory_working_set_bytes: u64,
    pub data_dir: String,
    #[serde(default)]
    pub showcase_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WidgetSummary {
    pub id: String,
    pub name: String,
    pub dir: String,
    pub bounds: Rect,
    pub layer: WindowLayer,
    pub click_through: ClickThroughMode,
    pub backdrop: BackdropMode,
    pub revision: u64,
    pub revisions_count: usize,
    pub status: String,
    pub last_error: Option<String>,
    pub js_eval_ms: f64,
    pub render_ms: f64,
    pub js_memory_bytes: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WidgetInspectReport {
    pub summary: WidgetSummary,
    pub tree: Option<LayoutTreeReport>,
    pub console_logs: Vec<String>,
    pub warnings: Vec<String>,
    pub screenshot_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WidgetUpsertParams {
    pub dir: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct WidgetMoveParams {
    pub id: String,
    #[serde(default)]
    pub x: Option<i32>,
    #[serde(default)]
    pub y: Option<i32>,
    #[serde(default)]
    pub monitor: Option<MonitorTarget>,
    #[serde(default)]
    pub anchor: Option<Anchor>,
    #[serde(default)]
    pub layer: Option<WindowLayer>,
    #[serde(default)]
    pub click_through: Option<ClickThroughMode>,
    #[serde(default)]
    pub backdrop: Option<BackdropMode>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WidgetRollbackParams {
    pub id: String,
    #[serde(default)]
    pub revision: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WidgetInspectParams {
    pub id: String,
    #[serde(default)]
    pub screenshot_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WallpaperPalette {
    pub dominant_hex: String,
    pub accent_hex: String,
    pub average_luminance: f32,
    pub is_dark: bool,
    pub recommended_text_hex: String,
    pub contrast_ratio: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SensorMockParams {
    pub topic: String,
    #[serde(default)]
    pub data: Option<Value>,
}
