use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::time::Instant;

use lightitup_protocol::{Diagnostic, LayoutTreeReport, Render3dStats, NodeKind, Rect, RuntimeKind, ScalarOrPx, StyleProps, WidgetManifest, WidgetNode};
use lightitup_render::{
    D2dHeadlessRenderer, InteractionState, compute_layout_with_interaction, resolve_widget_assets,
};
use lightitup_runtime::{
    JsRenderConfig, build_webview_bridge_html, detect_webview2_runtime,
    render_declarative_widget, render_js_widget, render_process_widget,
};
use lightitup_sources::{
    BuiltinCollector, TopicBus, encode_b64, evaluate_source_spec, is_builtin_topic,
};
use lightitup_win::{get_desktop_wallpaper_path, list_monitors, resolve_widget_rect, select_monitor};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftVariant {
    pub name: String,
    #[serde(default)]
    pub mocks: BTreeMap<String, Value>,
    #[serde(default)]
    pub hover_key: Option<String>,
    #[serde(default)]
    pub active_key: Option<String>,
    #[serde(default)]
    pub out_path: Option<String>,
}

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
    #[serde(default)]
    pub composite_wallpaper: bool,
    #[serde(default)]
    pub rect: Option<Rect>,
    #[serde(default)]
    pub hover_key: Option<String>,
    #[serde(default)]
    pub active_key: Option<String>,
    #[serde(default)]
    pub variants: Vec<DraftVariant>,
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
    /// Actionable errors/warnings (3D assets, WGSL, recorder props, frame checks).
    #[serde(default)]
    pub diagnostics: Vec<Diagnostic>,
    #[serde(default)]
    pub stats3d: Option<Render3dStats>,
    pub console_logs: Vec<String>,
    pub out_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub png_base64: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variant_results: Vec<StateMatrixItem>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StateMatrixRequest {
    #[serde(default)]
    pub dir: Option<String>,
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
    pub out_dir: Option<String>,
    #[serde(default)]
    pub include_png_base64: bool,
    #[serde(default)]
    pub composite_wallpaper: bool,
    #[serde(default)]
    pub hover_key: Option<String>,
    #[serde(default)]
    pub active_key: Option<String>,
    #[serde(default)]
    pub variants: Vec<DraftVariant>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StateMatrixItem {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub clipped_count: usize,
    pub tree: LayoutTreeReport,
    pub out_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub png_base64: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StateMatrixResult {
    pub widget_id: String,
    pub items: Vec<StateMatrixItem>,
}

/// Renders either an on-disk widget bundle or an inline TSX draft headlessly via Direct2D.
pub fn render_draft_preview(req: &DraftPreviewRequest) -> Result<(DraftPreviewResult, Vec<u8>), String> {
    let mut bus = TopicBus::new();
    let mut collector = BuiltinCollector::new();

    let (
        widget_id,
        runtime_kind,
        base_dir,
        entry_name,
        source_code,
        viewport_w,
        viewport_h,
        window_cfg,
    ) = if let Some(dir_str) = &req.dir {
        let dir = Path::new(dir_str);
        let manifest_str = fs::read_to_string(dir.join("widget.toml"))
            .map_err(|e| format!("failed to read `{}/widget.toml`: {e}", dir.display()))?;
        let manifest =
            WidgetManifest::from_toml_str(&manifest_str).map_err(|e| e.to_string())?;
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
            if bus.get_data(perm).is_none() && is_builtin_topic(perm) {
                bus.publish(collector.read(perm));
            }
        }
        (
            manifest.id,
            manifest.runtime,
            Some(dir.to_path_buf()),
            manifest.entry,
            code,
            req.width.unwrap_or(manifest.window.width),
            req.height.unwrap_or(manifest.window.height),
            manifest.window,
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
            RuntimeKind::Js,
            None,
            "draft.tsx".to_string(),
            code.clone(),
            req.width.unwrap_or(360.0),
            req.height.unwrap_or(180.0),
            Default::default(),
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

    let data_map = bus.snapshot_data_map();
    let eval_start = Instant::now();
    let (mut tree, js_eval_ms, js_memory_bytes, console_logs) = match runtime_kind {
        RuntimeKind::Js => {
            let js_out = render_js_widget(
                &source_code,
                &data_map,
                &theme_val,
                &json!({}),
                &JsRenderConfig {
                    entry_name: entry_name.clone(),
                    ..Default::default()
                },
            )
            .map_err(|e| e.to_string())?;
            (
                js_out.tree,
                js_out.eval_ms,
                js_out.js_memory_bytes,
                js_out.console_logs,
            )
        }
        RuntimeKind::Declarative => {
            let t = render_declarative_widget(
                &source_code,
                &entry_name,
                &data_map,
                &theme_val,
                &json!({}),
            )
            .map_err(|e| e.to_string())?;
            (t, eval_start.elapsed().as_secs_f64() * 1000.0, 0, Vec::new())
        }
        RuntimeKind::Process => {
            let dir_ref = base_dir
                .as_deref()
                .ok_or("process runtime preview requires `dir`")?;
            let t = render_process_widget(
                &widget_id,
                &dir_ref.join(&entry_name),
                Some(dir_ref),
                &data_map,
                &json!({}),
                Rect {
                    x: 0,
                    y: 0,
                    width: viewport_w.ceil().max(1.0) as i32,
                    height: viewport_h.ceil().max(1.0) as i32,
                },
                3000,
            )
            .map_err(|e| e.to_string())?;
            (t, eval_start.elapsed().as_secs_f64() * 1000.0, 0, Vec::new())
        }
        RuntimeKind::Webview => {
            let probe = detect_webview2_runtime();
            let _bridged = build_webview_bridge_html(&source_code, &data_map, &theme_val);
            let tree = WidgetNode {
                kind: NodeKind::Box,
                class_name: Some("p-4 rounded-xl bg-black/75 border border-white/15 flex flex-col gap-2".into()),
                style: StyleProps {
                    width: Some(ScalarOrPx::Px(viewport_w)),
                    height: Some(ScalarOrPx::Px(viewport_h)),
                    ..Default::default()
                },
                children: vec![WidgetNode {
                    kind: NodeKind::Text,
                    style: StyleProps {
                        font_size: Some(13.0),
                        color: Some("#ffffff".into()),
                        ..Default::default()
                    },
                    text: Some(format!(
                        "WebView2 ({}) loader={}",
                        probe.runtime_version.as_deref().unwrap_or("unavailable"),
                        probe.loader_dll_found
                    )),
                    ..Default::default()
                }],
                ..Default::default()
            };
            (
                tree,
                eval_start.elapsed().as_secs_f64() * 1000.0,
                0,
                Vec::new(),
            )
        }
    };

    let mut diagnostics = resolve_widget_assets(&mut tree, base_dir.as_deref());
    let render_start = Instant::now();
    let renderer = D2dHeadlessRenderer::new().map_err(|e| e.to_string())?;
    let interaction = InteractionState {
        hovered_key: req.hover_key.clone(),
        active_key: req.active_key.clone(),
    };
    let mut layout = compute_layout_with_interaction(&tree, viewport_w, viewport_h, &renderer, &interaction)
        .map_err(|e| e.to_string())?;
    if js_eval_ms > 40.0 {
        layout.report.warnings.push(format!(
            "jsEvalMs ({js_eval_ms:.1} ms) is high — omit Geometry3D.normals so native Rust computes smooth normals, or use ctx.lathe/loft/tube/extrude"
        ));
    }
    let width = layout.width.ceil().max(1.0) as u32;
    let height = layout.height.ceil().max(1.0) as u32;
    let png_bytes = if req.composite_wallpaper
        && let Some(wp_path) = get_desktop_wallpaper_path()
    {
        let monitors = list_monitors().unwrap_or_default();
        let target_rect = req
            .rect
            .clone()
            .unwrap_or_else(|| resolve_widget_rect(&window_cfg, width as i32, height as i32, &monitors));
        let mon_bounds = select_monitor(&window_cfg.monitor, &monitors)
            .map(|m| m.bounds.clone())
            .unwrap_or(Rect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            });
        renderer
            .render_to_png_over_wallpaper(&layout, &wp_path, &target_rect, &mon_bounds, true)
            .unwrap_or_else(|_| renderer.render_to_png(&layout).unwrap_or_default())
    } else {
        renderer
            .render_to_png(&layout)
            .map_err(|e| e.to_string())?
    };
    let render_ms = render_start.elapsed().as_secs_f64() * 1000.0;
    diagnostics.extend(renderer.take_diagnostics());
    let stats3d = renderer.take_stats3d();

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

    let mut variant_results = Vec::new();
    for var in &req.variants {
        let mut merged_mocks = req.mocks.clone();
        for (k, v) in &var.mocks {
            merged_mocks.insert(k.clone(), v.clone());
        }
        let sub_req = DraftPreviewRequest {
            dir: req.dir.clone(),
            code: req.code.clone(),
            width: req.width,
            height: req.height,
            mocks: merged_mocks,
            theme: req.theme.clone(),
            out_path: var.out_path.clone(),
            include_png_base64: req.include_png_base64,
            composite_wallpaper: req.composite_wallpaper,
            rect: req.rect.clone(),
            hover_key: var.hover_key.clone(),
            active_key: var.active_key.clone(),
            variants: Vec::new(),
        };
        let (sub_res, _) = render_draft_preview(&sub_req)?;
        variant_results.push(StateMatrixItem {
            name: var.name.clone(),
            width: sub_res.width,
            height: sub_res.height,
            clipped_count: sub_res.tree.clipped_nodes.len(),
            tree: sub_res.tree,
            out_path: sub_res.out_path,
            png_base64: sub_res.png_base64,
        });
    }

    Ok((
        DraftPreviewResult {
            widget_id,
            width,
            height,
            js_eval_ms,
            render_ms,
            js_memory_bytes,
            tree: layout.report,
            diagnostics,
            stats3d,
            console_logs,
            out_path: saved_path,
            png_base64,
            variant_results,
        },
        png_bytes,
    ))
}

/// Renders a multi-state / multi-mock comparison matrix (`default`, `hover`, `active`, plus custom variants).
pub fn render_state_matrix(
    req: &StateMatrixRequest,
) -> Result<(StateMatrixResult, Vec<(String, Vec<u8>)>), String> {
    let base_req = DraftPreviewRequest {
        dir: req.dir.clone(),
        code: req.code.clone(),
        width: req.width,
        height: req.height,
        mocks: req.mocks.clone(),
        theme: req.theme.clone(),
        out_path: req
            .out_dir
            .as_ref()
            .map(|d| Path::new(d).join("default.png").to_string_lossy().into_owned()),
        include_png_base64: req.include_png_base64,
        composite_wallpaper: req.composite_wallpaper,
        rect: None,
        hover_key: None,
        active_key: None,
        variants: Vec::new(),
    };
    let (default_res, default_png) = render_draft_preview(&base_req)?;
    let auto_key = default_res
        .tree
        .nodes
        .iter()
        .find_map(|n| n.key.clone());
    let hover_target = req.hover_key.clone().or_else(|| auto_key.clone());
    let active_target = req.active_key.clone().or(auto_key);

    let mut items = vec![StateMatrixItem {
        name: "default".into(),
        width: default_res.width,
        height: default_res.height,
        clipped_count: default_res.tree.clipped_nodes.len(),
        tree: default_res.tree,
        out_path: default_res.out_path,
        png_base64: default_res.png_base64,
    }];
    let mut pngs = vec![("default".to_string(), default_png)];

    let mut specs = vec![
        DraftVariant {
            name: "hover".into(),
            mocks: BTreeMap::new(),
            hover_key: hover_target,
            active_key: None,
            out_path: req
                .out_dir
                .as_ref()
                .map(|d| Path::new(d).join("hover.png").to_string_lossy().into_owned()),
        },
        DraftVariant {
            name: "active".into(),
            mocks: BTreeMap::new(),
            hover_key: None,
            active_key: active_target,
            out_path: req
                .out_dir
                .as_ref()
                .map(|d| Path::new(d).join("active.png").to_string_lossy().into_owned()),
        },
    ];
    for mut var in req.variants.clone() {
        if var.out_path.is_none()
            && let Some(d) = &req.out_dir
        {
            var.out_path = Some(
                Path::new(d)
                    .join(format!("{}.png", var.name))
                    .to_string_lossy()
                    .into_owned(),
            );
        }
        specs.push(var);
    }

    for var in specs {
        let mut merged_mocks = req.mocks.clone();
        for (k, v) in var.mocks {
            merged_mocks.insert(k, v);
        }
        let v_req = DraftPreviewRequest {
            dir: req.dir.clone(),
            code: req.code.clone(),
            width: req.width,
            height: req.height,
            mocks: merged_mocks,
            theme: req.theme.clone(),
            out_path: var.out_path,
            include_png_base64: req.include_png_base64,
            composite_wallpaper: req.composite_wallpaper,
            rect: None,
            hover_key: var.hover_key,
            active_key: var.active_key,
            variants: Vec::new(),
        };
        let (v_res, v_png) = render_draft_preview(&v_req)?;
        items.push(StateMatrixItem {
            name: var.name.clone(),
            width: v_res.width,
            height: v_res.height,
            clipped_count: v_res.tree.clipped_nodes.len(),
            tree: v_res.tree,
            out_path: v_res.out_path,
            png_base64: v_res.png_base64,
        });
        pngs.push((var.name, v_png));
    }

    Ok((
        StateMatrixResult {
            widget_id: default_res.widget_id,
            items,
        },
        pngs,
    ))
}

