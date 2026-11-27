use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::WidgetNode;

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
