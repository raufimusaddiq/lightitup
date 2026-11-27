use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::time::Instant;

use lightitup_protocol::{LayoutTreeReport, WidgetManifest};
use lightitup_render::{D2dHeadlessRenderer, compute_layout};
use lightitup_runtime::{JsRenderConfig, render_js_widget};
use lightitup_sources::{BuiltinCollector, TopicBus, encode_b64, evaluate_source_spec};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftPreviewRequest {
    /// Path to a widget bundle directory containing `widget.toml` (optional when `code` is provided).
    #[serde(default)]
    pub dir: Option<String>,
    /// Inline TSX/JSX source code for rapid agent draft iteration without writing to disk.
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub width: Option<f32>,
    #[serde(default)]
    pub height: Option<f32>,
    #[serde(default)]
    pub mocks: BTreeMap<String, Value>,
    #[serde(default)]
    pub theme: BTreeMap<String, Value>,
    #[serde(default)]
    pub out_path: Option<String>,
    #[serde(default)]
    pub include_png_base64: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftPreviewResult {
    pub widget_id: String,
    pub width: u32,
    pub height: u32,
    pub js_eval_ms: f64,
    pub render_ms: f64,
    pub js_memory_bytes: usize,
    pub tree: LayoutTreeReport,
    pub console_logs: Vec<String>,
    pub out_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub png_base64: Option<String>,
}

/// Renders either an on-disk widget bundle or an inline TSX draft headlessly via Direct2D.
pub fn render_draft_preview(req: &DraftPreviewRequest) -> Result<(DraftPreviewResult, Vec<u8>), String> {
    let mut bus = TopicBus::new();
    let mut collector = BuiltinCollector::new();

    let (widget_id, entry_name, source_code, viewport_w, viewport_h) = if let Some(dir_str) =
        &req.dir
    {
        let dir = Path::new(dir_str);
        let manifest_str = fs::read_to_string(dir.join("widget.toml"))
            .map_err(|e| format!("failed to read `{}/widget.toml`: {e}", dir.display()))?;
        let manifest = WidgetManifest::from_toml_str(&manifest_str).map_err(|e| e.to_string())?;
        let code = if let Some(inline) = &req.code {
            inline.clone()
        } else {
            fs::read_to_string(dir.join(&manifest.entry))
                .map_err(|e| format!("failed to read `{}`: {e}", manifest.entry))?
        };
        for src in &manifest.sources {
            bus.publish(evaluate_source_spec(src, &mut collector, Some(dir)));
        }
        for perm in &manifest.permissions.sources {
            if bus.get_data(perm).is_none() && perm.starts_with("system.") {
                bus.publish(collector.read(perm));
            }
        }
        (
            manifest.id,
            manifest.entry,
            code,
            req.width.unwrap_or(manifest.window.width),
            req.height.unwrap_or(manifest.window.height),
        )
    } else if let Some(code) = &req.code {
        // Pre-populate core builtin sensors for zero-manifest inline drafts.
        for topic in ["system.time", "system.cpu", "system.memory"] {
            if !req.mocks.contains_key(topic) {
                bus.publish(collector.read(topic));
            }
        }
        (
            "draft-widget".to_string(),
            "draft.tsx".to_string(),
            code.clone(),
            req.width.unwrap_or(360.0),
            req.height.unwrap_or(180.0),
        )
    } else {
        return Err("provide either `dir` or `code` for widget preview".into());
    };

    for (topic, val) in &req.mocks {
        bus.set_mock(topic.clone(), val.clone());
    }

    let theme_val = Value::Object(
        req.theme
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
    );

    let js_out = render_js_widget(
        &source_code,
        &bus.snapshot_data_map(),
        &theme_val,
        &json!({}),
        &JsRenderConfig {
            entry_name,
            ..Default::default()
        },
    )
    .map_err(|e| e.to_string())?;

    let render_start = Instant::now();
    let renderer = D2dHeadlessRenderer::new().map_err(|e| e.to_string())?;
    let layout = compute_layout(&js_out.tree, viewport_w, viewport_h, &renderer)
        .map_err(|e| e.to_string())?;
    let width = layout.width.ceil().max(1.0) as u32;
    let height = layout.height.ceil().max(1.0) as u32;
    let png_bytes = renderer
        .render_to_png(&layout)
        .map_err(|e| e.to_string())?;
    let render_ms = render_start.elapsed().as_secs_f64() * 1000.0;

    let saved_path = if let Some(out_str) = &req.out_path {
        let p = Path::new(out_str);
        if let Some(parent) = p.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(p, &png_bytes).map_err(|e| e.to_string())?;
        Some(out_str.clone())
    } else {
        None
    };

    let png_base64 = if req.include_png_base64 {
        Some(encode_b64(&png_bytes))
    } else {
        None
    };

    Ok((
        DraftPreviewResult {
            widget_id,
            width,
            height,
            js_eval_ms: js_out.eval_ms,
            render_ms,
            js_memory_bytes: js_out.js_memory_bytes,
            tree: layout.report,
            console_logs: js_out.console_logs,
            out_path: saved_path,
            png_base64,
        },
        png_bytes,
    ))
}
