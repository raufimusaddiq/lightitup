//! Native Model Context Protocol (MCP) server for LightItUp supporting both `stdio` and
//! hardened localhost-only Streamable HTTP (`127.0.0.1`, bearer token + `Origin` check).

use std::collections::BTreeMap;
use std::io::{self, BufRead, Write};
use std::net::SocketAddr;
use std::sync::Arc;

use lightitup_daemon::{DEFAULT_PIPE_NAME, PipeClient};
pub use lightitup_daemon::policy::is_loopback_http_origin;
use lightitup_sources::{
    BuiltinCollector, fetch_http_source, read_fs_source, read_shm_source, run_command_source,
    test_stream_source,
};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tracing::info;

use crate::codemode::{CodemodeConfig, build_desktop_context, execute_codemode};
use crate::preview::{
    DraftPreviewRequest, StateMatrixRequest, render_draft_preview, render_state_matrix,
};
use crate::{agent_guide_md, codemode_sdk_dts, widget_sdk_dts};

#[derive(Debug, Clone)]
pub struct McpServerConfig {
    pub pipe_name: String,
}

impl Default for McpServerConfig {
    fn default() -> Self {
        Self {
            pipe_name: DEFAULT_PIPE_NAME.to_string(),
        }
    }
}

/// Handles a single JSON-RPC 2.0 MCP message and returns an optional response (`None` for notifications).
pub fn handle_mcp_message(msg: &Value, cfg: &McpServerConfig) -> Option<Value> {
    let id = msg.get("id").cloned();
    let method = msg.get("method").and_then(|v| v.as_str()).unwrap_or("");
    let params = msg.get("params").cloned().unwrap_or_else(|| json!({}));

    // A JSON-RPC notification is exactly a message without an `id`; a message
    // with an `id` is a request and always gets a response (even when its
    // method name starts with `notifications/`).
    if id.is_none() {
        return None;
    }
    let id = id.unwrap();

    let result: Result<Value, (i64, String)> = match method {
        "initialize" => Ok(json!({
            "protocolVersion": "2024-11-05",
            "capabilities": {
                "tools": { "listChanged": false },
                "resources": { "subscribe": false, "listChanged": false },
                "prompts": { "listChanged": false }
            },
            "serverInfo": {
                "name": "lightitup",
                "version": env!("CARGO_PKG_VERSION")
            }
        })),
        "ping" => Ok(json!({})),
        "resources/list" => {
            let mut resources = vec![
                json!({
                    "uri": "lightitup://sdk/widget.d.ts",
                    "name": "LightItUp Widget TSX SDK",
                    "mimeType": "text/typescript"
                }),
                json!({
                    "uri": "lightitup://sdk/codemode.d.ts",
                    "name": "LightItUp Codemode Sandbox SDK",
                    "mimeType": "text/typescript"
                }),
                json!({
                    "uri": "lightitup://sdk/guide.md",
                    "name": "LightItUp Agent Co-Design Guide",
                    "mimeType": "text/markdown"
                }),
                json!({
                    "uri": "lightitup://state/desktop",
                    "name": "Live Windows Desktop Context",
                    "mimeType": "application/json"
                }),
                json!({
                    "uri": "engine://monitors",
                    "name": "Connected Display Monitors",
                    "mimeType": "application/json"
                }),
                json!({
                    "uri": "engine://widgets",
                    "name": "Active Desktop Widgets",
                    "mimeType": "application/json"
                }),
                json!({
                    "uri": "engine://sources",
                    "name": "Available Built-in Datasource Topics",
                    "mimeType": "application/json"
                }),
                json!({
                    "uri": "engine://theme",
                    "name": "Live Shared Theme Tokens",
                    "mimeType": "application/json"
                }),
            ];
            if let Ok(widgets) = PipeClient::new(&cfg.pipe_name).call_blocking("widget.list", json!({}))
                && let Some(arr) = widgets.as_array()
            {
                for w in arr {
                    if let Some(wid) = w.get("id").and_then(|v| v.as_str()) {
                        resources.push(json!({
                            "uri": format!("widget://{wid}/manifest"),
                            "name": format!("Widget `{wid}` Manifest (widget.toml)"),
                            "mimeType": "application/toml"
                        }));
                        resources.push(json!({
                            "uri": format!("widget://{wid}/tree.json"),
                            "name": format!("Widget `{wid}` Layout Tree"),
                            "mimeType": "application/json"
                        }));
                        resources.push(json!({
                            "uri": format!("widget://{wid}/logs"),
                            "name": format!("Widget `{wid}` Console Logs & Warnings"),
                            "mimeType": "application/json"
                        }));
                    }
                }
            }
            Ok(json!({ "resources": resources }))
        }
        "resources/read" => {
            let uri = params.get("uri").and_then(|v| v.as_str()).unwrap_or("");
            match uri {
                "lightitup://sdk/widget.d.ts" => Ok(json!({
                    "contents": [{ "uri": uri, "mimeType": "text/typescript", "text": widget_sdk_dts() }]
                })),
                "lightitup://sdk/codemode.d.ts" => Ok(json!({
                    "contents": [{ "uri": uri, "mimeType": "text/typescript", "text": codemode_sdk_dts() }]
                })),
                "lightitup://sdk/guide.md" => Ok(json!({
                    "contents": [{ "uri": uri, "mimeType": "text/markdown", "text": agent_guide_md() }]
                })),
                "lightitup://state/desktop" => {
                    let ctx = build_desktop_context(&cfg.pipe_name);
                    Ok(json!({
                        "contents": [{
                            "uri": uri,
                            "mimeType": "application/json",
                            "text": serde_json::to_string_pretty(&ctx).unwrap_or_default()
                        }]
                    }))
                }
                "engine://monitors" => {
                    let monitors = lightitup_win::list_monitors().unwrap_or_default();
                    Ok(json!({
                        "contents": [{
                            "uri": uri,
                            "mimeType": "application/json",
                            "text": serde_json::to_string_pretty(&monitors).unwrap_or_default()
                        }]
                    }))
                }
                "engine://widgets" => {
                    let widgets = PipeClient::new(&cfg.pipe_name)
                        .call_blocking("widget.list", json!({}))
                        .unwrap_or_else(|_| json!([]));
                    Ok(json!({
                        "contents": [{
                            "uri": uri,
                            "mimeType": "application/json",
                            "text": serde_json::to_string_pretty(&widgets).unwrap_or_default()
                        }]
                    }))
                }
                "engine://sources" => {
                    let topics = lightitup_sources::list_builtin_topics();
                    Ok(json!({
                        "contents": [{
                            "uri": uri,
                            "mimeType": "application/json",
                            "text": serde_json::to_string_pretty(&topics).unwrap_or_default()
                        }]
                    }))
                }
                "engine://theme" => {
                    let theme = PipeClient::new(&cfg.pipe_name)
                        .call_blocking("theme.get", json!({}))
                        .unwrap_or_else(|_| json!({}));
                    Ok(json!({
                        "contents": [{
                            "uri": uri,
                            "mimeType": "application/json",
                            "text": serde_json::to_string_pretty(&theme).unwrap_or_default()
                        }]
                    }))
                }
                other if other.starts_with("widget://") => read_widget_resource(other, cfg),
                _ => Err((-32602, format!("unknown resource URI `{uri}`"))),
            }
        }
        "prompts/list" => Ok(json!({
            "prompts": [
                {
                    "name": "co_design_widget",
                    "description": "Co-design a native Direct2D desktop widget with live visual verification",
                    "arguments": [
                        { "name": "goal", "description": "What the widget should display or control", "required": true }
                    ]
                },
                {
                    "name": "audit_desktop_layout",
                    "description": "Inspect connected monitors, active widgets, and layout overlap/clipping",
                    "arguments": []
                },
                {
                    "name": "build_custom_source",
                    "description": "Synthesize a custom fs, http, or builtin datasource and verify its payload",
                    "arguments": [
                        { "name": "target", "description": "File path, local HTTP endpoint, or OS metric", "required": true }
                    ]
                }
            ]
        })),
        "prompts/get" => {
            let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            match name {
                "co_design_widget" => {
                    let goal = args.get("goal").and_then(|v| v.as_str()).unwrap_or("a desktop widget");
                    Ok(json!({
                        "description": "Closed-loop LightItUp widget Co-Design workflow",
                        "messages": [{
                            "role": "user",
                            "content": {
                                "type": "text",
                                "text": format!(
                                    "Co-design a native Windows 2D + 3D LightItUp widget for: {goal}.\n\
                                     1. Call `desktop_context` and `render_capabilities` to inspect monitors, DPI, DX12 3D GPU support, compositing rules, procedural mesh builders (`ctx.lathe`, `ctx.loft`, `ctx.tube`, `ctx.extrude`), exact `builtinActionSchemas`, and active widgets.\n\
                                     2. Read `lightitup://sdk/widget.d.ts` for exact 2D (`<canvas>`) and 3D (`CanvasContext3D`) signatures, and `lightitup://sdk/guide.md` for Widget-First Hierarchy, compositing cohesion (`textShadow` over 3D/wallpapers vs. split cards), and WGSL hook contracts.\n\
                                     3. For sculpted or organic 3D subjects (busts, creatures, columns, emblems, curls), use `ctx.loft` / `ctx.lathe` / `ctx.tube` / `ctx.extrude` (or `ctx.model(\"asset://...\")`) instead of stacking bare spheres and boxes, and add an IBL `ctx.environment` + material WGSL hooks for realistic contrast.\n\
                                     4. Enforce Widget-First Hierarchy: the primary glanceable readout (clock, track, weather, or key metrics) must be bold and readable in 0.2s in calm negative space, never buried under bright bloom or grid highlights.\n\
                                     5. Use `widget_preview_draft` to render a headless PNG + layout tree; fix every `error` in `diagnostics`, then perform genuine visual self-critique across 2-4 rounds even after `diagnostics` is empty (check silhouette, proportions, material contrast, and HUD legibility), and verify 0 clipped/zero-sized nodes.\n\
                                     6. Deploy with `widget_upsert` only after verifying the rendered PNG."
                                )
                            }
                        }]
                    }))
                }
                "audit_desktop_layout" => Ok(json!({
                    "description": "Audit active LightItUp desktop layout",
                    "messages": [{
                        "role": "user",
                        "content": {
                            "type": "text",
                            "text": "Call `desktop_context` and `widget_list`, check for overlapping bounds or degraded widgets, and propose exact `widget_move` adjustments."
                        }
                    }]
                })),
                "build_custom_source" => {
                    let target = args.get("target").and_then(|v| v.as_str()).unwrap_or("local data source");
                    Ok(json!({
                        "description": "Build and verify a custom LightItUp datasource",
                        "messages": [{
                            "role": "user",
                            "content": {
                                "type": "text",
                                "text": format!("Use `source_test` to probe `{target}` first, inspect its JSON schema, and wire it into `widget.toml` [[sources]].")
                            }
                        }]
                    }))
                }
                _ => Err((-32602, format!("unknown prompt `{name}`"))),
            }
        }
        "tools/list" => Ok(json!({ "tools": mcp_tool_definitions() })),
        "tools/call" => {
            let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            call_mcp_tool(name, args, cfg).map_err(|e| (-32000, e))
        }
        _ => Err((-32601, format!("method not found: `{method}`"))),
    };

    Some(match result {
        Ok(res) => json!({ "jsonrpc": "2.0", "id": id, "result": res }),
        Err((code, message)) => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": code, "message": message }
        }),
    })
}

fn mcp_tool_definitions() -> Value {
    json!([
        {
            "name": "desktop_context",
            "description": "Inspect Windows desktop host (SHELLDLL_DefView), monitors/DPI, DX12 3D GPU capabilities, and active widgets",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "render_capabilities",
            "description": "Inspect supported 2D Direct2D canvas primitives, 3D wgpu DX12 scene primitives, and WGSL shader uniforms",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "source_test",
            "description": "Test a builtin, fs, http, shm, stream (ws/sse), or structured argv command datasource and return its live TopicEnvelope payload",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "kind": { "type": "string", "enum": ["builtin", "fs", "http", "shm", "command", "stream"] },
                    "topic": { "type": "string" },
                    "path": { "type": "string" },
                    "parser": { "type": "string" },
                    "url": { "type": "string" },
                    "method": { "type": "string" },
                    "protocol": { "type": "string" },
                    "timeoutMs": { "type": "integer" },
                    "name": { "type": "string" },
                    "maxBytes": { "type": "integer" },
                    "cmd": { "type": "array", "items": { "type": "string" } }
                },
                "required": ["kind"]
            }
        },
        {
            "name": "widget_preview_draft",
            "description": "Render a 2D or 3D (<canvas3d>, <scene3d>, <shader>) widget bundle or inline TSX draft headlessly via Direct2D + wgpu DX12 and return the PNG image + a report with the layout tree, `diagnostics` (errors/warnings with fix hints: WGSL errors at your line numbers, unknown props, bad assets, black/blown-out frames, meshes outside the view) and `stats3d`",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "dir": { "type": "string" },
                    "code": { "type": "string" },
                    "width": { "type": "number" },
                    "height": { "type": "number" },
                    "mocks": { "type": "object" },
                    "theme": { "type": "object" },
                    "outPath": { "type": "string" }
                }
            }
        },
        {
            "name": "widget_list",
            "description": "List all active widgets running on lightitup-daemon",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "widget_upsert",
            "description": "Load or hot-update a widget bundle onto the live Windows desktop daemon",
            "inputSchema": {
                "type": "object",
                "properties": { "dir": { "type": "string" } },
                "required": ["dir"]
            }
        },
        {
            "name": "widget_move",
            "description": "Move, re-anchor, or update window layer/click-through/backdrop on a live widget",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": { "type": "string" },
                    "x": { "type": "integer" },
                    "y": { "type": "integer" },
                    "anchor": { "type": "string" },
                    "layer": { "type": "string" },
                    "clickThrough": { "type": "string" },
                    "backdrop": { "type": "string" }
                },
                "required": ["id"]
            }
        },
        {
            "name": "widget_rollback",
            "description": "Roll back a live widget to its previous or specified revision snapshot",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": { "type": "string" },
                    "revision": { "type": "integer" }
                },
                "required": ["id"]
            }
        },
        {
            "name": "widget_remove",
            "description": "Close and remove a widget from the live desktop daemon",
            "inputSchema": {
                "type": "object",
                "properties": { "id": { "type": "string" } },
                "required": ["id"]
            }
        },
        {
            "name": "widget_inspect",
            "description": "Inspect live widget bounds, layout tree, errors, and optional PNG screenshot",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": { "type": "string" },
                    "screenshotPath": { "type": "string" }
                },
                "required": ["id"]
            }
        },
        {
            "name": "sensor_mock",
            "description": "Override or clear a datasource topic payload on the live daemon",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "topic": { "type": "string" },
                    "data": {}
                },
                "required": ["topic"]
            }
        },
        {
            "name": "theme_set",
            "description": "Update shared workspace theme tokens exposed via useTheme() across live widgets",
            "inputSchema": { "type": "object" }
        },
        {
            "name": "data_push",
            "description": "Push a transient event or structured payload onto a named topic with optional TTL expiry",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "topic": { "type": "string" },
                    "data": {},
                    "ttlMs": { "type": "integer" }
                },
                "required": ["topic", "data"]
            }
        },
        {
            "name": "widget_action",
            "description": "Execute a declared action (`builtin`, `fs`, `http`, `command`, `emit`) on a live widget",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": { "type": "string" },
                    "action": { "type": "string" },
                    "args": { "type": "object" }
                },
                "required": ["id", "action"]
            }
        },
        {
            "name": "group_control",
            "description": "List or control widget groups atomically (`list`, `show`, `hide`, `toggle`, `reload`)",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "op": { "type": "string", "enum": ["list", "show", "hide", "toggle", "reload"] },
                    "group": { "type": "string" }
                },
                "required": ["op"]
            }
        },
        {
            "name": "policy_control",
            "description": "Inspect or update daemon security policy mode (`balanced`, `strict`, `dev`) and capability approvals",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "op": { "type": "string", "enum": ["get", "set", "approve"] },
                    "mode": { "type": "string", "enum": ["balanced", "strict", "dev"] },
                    "id": { "type": "string" },
                    "capability": { "type": "string" }
                },
                "required": ["op"]
            }
        },
        {
            "name": "widget_preview_states",
            "description": "Render a state & mock comparison matrix (`default`, `hover`, `active`, plus custom mock variants) as multimodal PNGs",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "dir": { "type": "string" },
                    "code": { "type": "string" },
                    "width": { "type": "number" },
                    "height": { "type": "number" },
                    "mocks": { "type": "object" },
                    "theme": { "type": "object" },
                    "hoverKey": { "type": "string" },
                    "activeKey": { "type": "string" },
                    "variants": { "type": "array" }
                }
            }
        },
        {
            "name": "widget_stage",
            "description": "Load and verify a widget into hidden staged state on the daemon for screenshot inspection before promoting it live",
            "inputSchema": {
                "type": "object",
                "properties": { "dir": { "type": "string" } },
                "required": ["dir"]
            }
        },
        {
            "name": "widget_promote",
            "description": "Promote a staged widget onto the live desktop window surface",
            "inputSchema": {
                "type": "object",
                "properties": { "id": { "type": "string" } },
                "required": ["id"]
            }
        },
        {
            "name": "hotkey_control",
            "description": "List, register, or unregister global Windows desktop hotkeys (`list`, `register`, `unregister`)",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "op": { "type": "string", "enum": ["list", "register", "unregister"] },
                    "chord": { "type": "string" },
                    "command": { "type": "string" }
                },
                "required": ["op"]
            }
        },
        {
            "name": "execute_code",
            "description": "Run a confined QuickJS-NG Codemode script with access to the Proxy-backed `engine` API",
            "inputSchema": {
                "type": "object",
                "properties": { "code": { "type": "string" } },
                "required": ["code"]
            }
        }
    ])
}

fn call_mcp_tool(name: &str, args: Value, cfg: &McpServerConfig) -> Result<Value, String> {
    match name {
        "desktop_context" => {
            let ctx = build_desktop_context(&cfg.pipe_name);
            Ok(text_tool_result(&ctx))
        }
        "render_capabilities" => {
            let caps = json!({
                "canvas2d": ["rect", "roundRect", "line", "circle", "arc", "bars", "text", "sparkline", "radialGlow"],
                "text": { "textShadow": true, "privateFonts": true },
                "compositing": "backdropBlur blurs the desktop wallpaper behind the window (not sibling <canvas3d> nodes); for 2D readouts over full-bleed 3D or transparent wallpapers, prefer frameless typography with textShadow in open negative space or a side-by-side split card.",
                "widgetHierarchy": "Widget-First Hierarchy: the primary glanceable readout (clock, track, weather, or key metrics) must be bold and readable in 0.2s in calm negative space — never crushed into edges or competing with bright bloom/grid highlights.",
                "builtinActions": [
                    "audio.set_volume", "audio.adjust_volume", "audio.toggle_mute",
                    "display.set_brightness", "display.adjust_brightness",
                    "media.play_pause", "media.next", "media.prev",
                    "os.wifi_toggle", "os.wifi_set", "os.bluetooth_toggle", "os.bluetooth_set",
                    "os.clipboard_set", "os.launch", "os.empty_recycle_bin", "os.lock"
                ],
                "builtinActionSchemas": crate::codemode::builtin_action_schemas(),
                "canvas3d": crate::codemode::canvas3d_capabilities(),
            });
            Ok(text_tool_result(&caps))
        }
        "source_test" => {
            let kind = args.get("kind").and_then(|v| v.as_str()).unwrap_or("builtin");
            let env = match kind {
                "fs" => {
                    let path = args.get("path").and_then(|v| v.as_str()).ok_or("missing `path`")?;
                    let parser = args.get("parser").and_then(|v| v.as_str()).unwrap_or("raw");
                    read_fs_source("fs-test", path, parser, None)
                }
                "http" => {
                    let url = args.get("url").and_then(|v| v.as_str()).ok_or("missing `url`")?;
                    let method = args.get("method").and_then(|v| v.as_str()).unwrap_or("GET");
                    let parser = args.get("parser").and_then(|v| v.as_str());
                    fetch_http_source("http-test", url, method, &BTreeMap::new(), parser)
                }
                "shm" => {
                    let name = args.get("name").and_then(|v| v.as_str()).ok_or("missing `name`")?;
                    let max_bytes = args
                        .get("maxBytes")
                        .and_then(|v| v.as_u64())
                        .map(|n| n as usize);
                    read_shm_source("shm-test", name, max_bytes)
                }
                "command" => {
                    let argv: Vec<String> = args
                        .get("cmd")
                        .and_then(|v| serde_json::from_value(v.clone()).ok())
                        .ok_or("missing string[] `cmd`")?;
                    let parser = args.get("parser").and_then(|v| v.as_str()).unwrap_or("raw");
                    run_command_source("cmd-test", &argv, parser, None, 4000)
                }
                "stream" => {
                    let url = args.get("url").and_then(|v| v.as_str()).ok_or("missing `url`")?;
                    let protocol = args
                        .get("protocol")
                        .and_then(|v| v.as_str())
                        .unwrap_or("ws");
                    let parser = args.get("parser").and_then(|v| v.as_str());
                    let timeout_ms = args.get("timeoutMs").and_then(|v| v.as_u64()).unwrap_or(2000);
                    test_stream_source("stream-test", url, protocol, parser, timeout_ms, None)
                }
                _ => {
                    let topic = args
                        .get("topic")
                        .and_then(|v| v.as_str())
                        .unwrap_or("system.time");
                    let mut collector = BuiltinCollector::new();
                    collector.read(topic)
                }
            };
            Ok(text_tool_result(&env))
        }
        "widget_preview_draft" => {
            let mut req: DraftPreviewRequest =
                serde_json::from_value(args).map_err(|e| format!("invalid preview args: {e}"))?;
            req.include_png_base64 = true;
            let (mut report, _) = render_draft_preview(&req)?;
            let b64 = report.png_base64.take().unwrap_or_default();
            let text_summary = serde_json::to_string_pretty(&report).unwrap_or_default();
            Ok(json!({
                "content": [
                    { "type": "image", "data": b64, "mimeType": "image/png" },
                    { "type": "text", "text": text_summary }
                ]
            }))
        }
        "execute_code" => {
            let code = args
                .get("code")
                .and_then(|v| v.as_str())
                .ok_or("missing `code` parameter")?;
            let out = execute_codemode(
                code,
                &CodemodeConfig {
                    pipe_name: cfg.pipe_name.clone(),
                    ..Default::default()
                },
            )?;
            Ok(text_tool_result(&out))
        }
        "widget_list" => {
            let v = PipeClient::new(&cfg.pipe_name)
                .call_blocking("widget.list", json!({}))
                .map_err(|e| e.to_string())?;
            Ok(text_tool_result(&v))
        }
        "widget_upsert" => {
            let v = PipeClient::new(&cfg.pipe_name)
                .call_blocking("widget.upsert", args)
                .map_err(|e| e.to_string())?;
            Ok(text_tool_result(&v))
        }
        "widget_move" => {
            let v = PipeClient::new(&cfg.pipe_name)
                .call_blocking("widget.move", args)
                .map_err(|e| e.to_string())?;
            Ok(text_tool_result(&v))
        }
        "widget_rollback" => {
            let v = PipeClient::new(&cfg.pipe_name)
                .call_blocking("widget.rollback", args)
                .map_err(|e| e.to_string())?;
            Ok(text_tool_result(&v))
        }
        "widget_remove" => {
            let v = PipeClient::new(&cfg.pipe_name)
                .call_blocking("widget.remove", args)
                .map_err(|e| e.to_string())?;
            Ok(text_tool_result(&v))
        }
        "widget_inspect" => {
            let v = PipeClient::new(&cfg.pipe_name)
                .call_blocking("widget.inspect", args)
                .map_err(|e| e.to_string())?;
            Ok(text_tool_result(&v))
        }
        "sensor_mock" => {
            let v = PipeClient::new(&cfg.pipe_name)
                .call_blocking("sensor.mock", args)
                .map_err(|e| e.to_string())?;
            Ok(text_tool_result(&v))
        }
        "theme_set" => {
            let v = PipeClient::new(&cfg.pipe_name)
                .call_blocking("theme.set", args)
                .map_err(|e| e.to_string())?;
            Ok(text_tool_result(&v))
        }
        "data_push" => {
            let v = PipeClient::new(&cfg.pipe_name)
                .call_blocking("data.push", args)
                .map_err(|e| e.to_string())?;
            Ok(text_tool_result(&v))
        }
        "widget_action" => {
            let v = PipeClient::new(&cfg.pipe_name)
                .call_blocking("widget.action", args)
                .map_err(|e| e.to_string())?;
            Ok(text_tool_result(&v))
        }
        "group_control" => {
            let op = args.get("op").and_then(|v| v.as_str()).unwrap_or("list");
            let method = match op {
                "list" => "group.list",
                "show" => "group.show",
                "hide" => "group.hide",
                "toggle" => "group.toggle",
                "reload" => "group.reload",
                other => return Err(format!("unsupported group op `{other}`")),
            };
            let v = PipeClient::new(&cfg.pipe_name)
                .call_blocking(method, args)
                .map_err(|e| e.to_string())?;
            Ok(text_tool_result(&v))
        }
        "policy_control" => {
            let op = args.get("op").and_then(|v| v.as_str()).unwrap_or("get");
            let method = match op {
                "get" => "policy.get",
                "set" => "policy.set",
                "approve" => "policy.approve",
                other => return Err(format!("unsupported policy op `{other}`")),
            };
            let v = PipeClient::new(&cfg.pipe_name)
                .call_blocking(method, args)
                .map_err(|e| e.to_string())?;
            Ok(text_tool_result(&v))
        }
        "widget_preview_states" => {
            let mut req: StateMatrixRequest =
                serde_json::from_value(args).map_err(|e| format!("invalid preview_states args: {e}"))?;
            req.include_png_base64 = true;
            let (mut report, _) = render_state_matrix(&req)?;
            let mut content = Vec::new();
            for item in &mut report.items {
                if let Some(b64) = item.png_base64.take() {
                    content.push(json!({ "type": "image", "data": b64, "mimeType": "image/png" }));
                }
            }
            content.push(json!({
                "type": "text",
                "text": serde_json::to_string_pretty(&report).unwrap_or_default()
            }));
            Ok(json!({ "content": content }))
        }
        "widget_stage" => {
            let v = PipeClient::new(&cfg.pipe_name)
                .call_blocking("widget.stage", args)
                .map_err(|e| e.to_string())?;
            Ok(text_tool_result(&v))
        }
        "widget_promote" => {
            let v = PipeClient::new(&cfg.pipe_name)
                .call_blocking("widget.promote", args)
                .map_err(|e| e.to_string())?;
            Ok(text_tool_result(&v))
        }
        "hotkey_control" => {
            let op = args.get("op").and_then(|v| v.as_str()).unwrap_or("list");
            let method = match op {
                "list" => "hotkey.list",
                "register" => "hotkey.register",
                "unregister" => "hotkey.unregister",
                other => return Err(format!("unsupported hotkey op `{other}`")),
            };
            let v = PipeClient::new(&cfg.pipe_name)
                .call_blocking(method, args)
                .map_err(|e| e.to_string())?;
            Ok(text_tool_result(&v))
        }
        _ => Err(format!("unknown tool `{name}`")),
    }
}

fn read_widget_resource(uri: &str, cfg: &McpServerConfig) -> Result<Value, (i64, String)> {
    let rest = &uri["widget://".len()..];
    let Some((wid, leaf)) = rest.split_once('/') else {
        return Err((-32602, format!("invalid widget resource URI `{uri}`")));
    };
    let report = PipeClient::new(&cfg.pipe_name)
        .call_blocking("widget.inspect", json!({ "id": wid }))
        .map_err(|e| (-32000, e.to_string()))?;
    match leaf {
        "manifest" => {
            let dir = report
                .get("summary")
                .and_then(|s| s.get("dir"))
                .and_then(|d| d.as_str())
                .unwrap_or("");
            let text = std::fs::read_to_string(std::path::Path::new(dir).join("widget.toml"))
                .map_err(|e| (-32000, e.to_string()))?;
            Ok(json!({
                "contents": [{ "uri": uri, "mimeType": "application/toml", "text": text }]
            }))
        }
        "tree.json" => {
            let tree = report.get("tree").cloned().unwrap_or(Value::Null);
            Ok(json!({
                "contents": [{
                    "uri": uri,
                    "mimeType": "application/json",
                    "text": serde_json::to_string_pretty(&tree).unwrap_or_default()
                }]
            }))
        }
        "logs" => {
            let logs = json!({
                "consoleLogs": report.get("consoleLogs").cloned().unwrap_or_else(|| json!([])),
                "warnings": report.get("warnings").cloned().unwrap_or_else(|| json!([])),
                "lastError": report.get("summary").and_then(|s| s.get("lastError")).cloned().unwrap_or(Value::Null),
            });
            Ok(json!({
                "contents": [{
                    "uri": uri,
                    "mimeType": "application/json",
                    "text": serde_json::to_string_pretty(&logs).unwrap_or_default()
                }]
            }))
        }
        _ => Err((-32602, format!("unknown widget resource `{leaf}`"))),
    }
}

fn text_tool_result<T: serde::Serialize>(val: &T) -> Value {
    json!({
        "content": [{
            "type": "text",
            "text": serde_json::to_string_pretty(val).unwrap_or_default()
        }]
    })
}

/// Runs the MCP server over standard input/output (newline-delimited JSON-RPC 2.0).
pub fn serve_mcp_stdio(cfg: McpServerConfig) -> io::Result<()> {
    let stdin = io::stdin();
    let mut stdout = io::stdout();

    for line in stdin.lock().lines() {
        let line = line?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let resp = match serde_json::from_str::<Value>(trimmed) {
            Ok(msg) => handle_mcp_message(&msg, &cfg),
            Err(err) => Some(json!({
                "jsonrpc": "2.0",
                "id": null,
                "error": { "code": -32700, "message": format!("parse error: {err}") }
            })),
        };
        if let Some(r) = resp {
            writeln!(stdout, "{}", serde_json::to_string(&r)?)?;
            stdout.flush()?;
        }
    }

    Ok(())
}

/// Gate for one raw HTTP request head: a loopback `Origin` and, when auth is
/// configured, an exact `Bearer` token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HttpGate {
    Allow,
    ForbiddenOrigin,
    Unauthorized,
}

pub fn check_mcp_http_request(head: &str, token: &str) -> HttpGate {
    let mut auth_ok = false;
    let mut origin_bad = false;
    for line in head.lines().skip(1) {
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim();
            if key == "authorization" && val == format!("Bearer {token}") {
                auth_ok = true;
            }
            if key == "origin" && !is_loopback_http_origin(val) {
                origin_bad = true;
            }
        }
    }
    if origin_bad {
        HttpGate::ForbiddenOrigin
    } else if !auth_ok {
        HttpGate::Unauthorized
    } else {
        HttpGate::Allow
    }
}

/// Runs a hardened localhost-only Streamable HTTP MCP server (`127.0.0.1` only, bearer token auth,
/// and strict `Origin` header validation to prevent browser CSRF / DNS rebinding).
pub async fn serve_mcp_http(
    addr: SocketAddr,
    bearer_token: String,
    cfg: McpServerConfig,
) -> Result<(), String> {
    if !addr.ip().is_loopback() {
        return Err("MCP HTTP server refuses non-loopback bind addresses (use 127.0.0.1)".into());
    }
    let listener = TcpListener::bind(addr)
        .await
        .map_err(|e| format!("failed to bind MCP HTTP on {addr}: {e}"))?;
    let cfg = Arc::new(cfg);
    let token = Arc::new(bearer_token);
    info!("LightItUp MCP HTTP listening on http://{addr}/mcp");

    loop {
        let (mut socket, _) = listener
            .accept()
            .await
            .map_err(|e| format!("accept failed: {e}"))?;
        let cfg = Arc::clone(&cfg);
        let token = Arc::clone(&token);

        tokio::spawn(async move {
            let mut buf = vec![0u8; 65536];
            let Ok(n) = socket.read(&mut buf).await else {
                return;
            };
            if n == 0 {
                return;
            }
            let raw = String::from_utf8_lossy(&buf[..n]);
            let Some((head, body)) = raw.split_once("\r\n\r\n") else {
                return;
            };

            match check_mcp_http_request(head, &token) {
                HttpGate::ForbiddenOrigin => {
                    let _ = write_http(&mut socket, "403 Forbidden", r#"{"error":"invalid origin"}"#).await;
                    return;
                }
                HttpGate::Unauthorized => {
                    let _ = write_http(&mut socket, "401 Unauthorized", r#"{"error":"missing bearer token"}"#).await;
                    return;
                }
                HttpGate::Allow => {}
            }

            let resp_body = match serde_json::from_str::<Value>(body.trim()) {
                Ok(msg) => match handle_mcp_message(&msg, &cfg) {
                    Some(r) => serde_json::to_string(&r).unwrap_or_default(),
                    None => "{}".to_string(),
                },
                Err(err) => json!({
                    "jsonrpc": "2.0",
                    "id": null,
                    "error": { "code": -32700, "message": format!("parse error: {err}") }
                })
                .to_string(),
            };

            let _ = write_http(&mut socket, "200 OK", &resp_body).await;
        });
    }
}

async fn write_http(
    socket: &mut tokio::net::TcpStream,
    status: &str,
    body: &str,
) -> io::Result<()> {
    let resp = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    socket.write_all(resp.as_bytes()).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_handles_initialize_resources_prompts_and_multimodal_preview() {
        let cfg = McpServerConfig::default();

        let init = handle_mcp_message(
            &json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }),
            &cfg,
        )
        .expect("initialize response");
        assert_eq!(init["result"]["serverInfo"]["name"], "lightitup");

        let sdk = handle_mcp_message(
            &json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "resources/read",
                "params": { "uri": "lightitup://sdk/widget.d.ts" }
            }),
            &cfg,
        )
        .expect("sdk read response");
        assert!(sdk["result"]["contents"][0]["text"]
            .as_str()
            .unwrap()
            .contains("CanvasContext2D"));

        let preview = handle_mcp_message(
            &json!({
                "jsonrpc": "2.0",
                "id": 3,
                "method": "tools/call",
                "params": {
                    "name": "widget_preview_draft",
                    "arguments": {
                        "code": "export default function W() { return <div style={{ width: 120, height: 60, background: '#111' }}><span style={{ color: '#fff', fontSize: 16 }}>OK</span></div>; }",
                        "width": 120,
                        "height": 60
                    }
                }
            }),
            &cfg,
        )
        .expect("preview response");
        assert_eq!(preview["result"]["content"][0]["type"], "image");
        assert_eq!(preview["result"]["content"][0]["mimeType"], "image/png");
        assert!(preview["result"]["content"][0]["data"].as_str().unwrap().len() > 100);

        // 3D asset props are a trust boundary: a raw filesystem path surfaces as a diagnostic.
        let p3d = handle_mcp_message(
            &json!({
                "jsonrpc": "2.0",
                "id": 30,
                "method": "tools/call",
                "params": {
                    "name": "widget_preview_draft",
                    "arguments": {
                        "code": "export default function W() { return <scene3d width={64} height={64} meshes={[{ primitive: 'box', map: 'C:/Windows/win.ini' }]} />; }",
                        "width": 64,
                        "height": 64
                    }
                }
            }),
            &cfg,
        )
        .expect("3d preview response");
        let summary: Value =
            serde_json::from_str(p3d["result"]["content"][1]["text"].as_str().unwrap()).unwrap();
        assert_eq!(summary["diagnostics"][0]["code"], "asset_path_rejected", "{summary}");
        assert!(summary["stats3d"]["drawCalls"].as_u64().unwrap() >= 1);

        let src_res = handle_mcp_message(
            &json!({
                "jsonrpc": "2.0",
                "id": 4,
                "method": "resources/read",
                "params": { "uri": "engine://sources" }
            }),
            &cfg,
        )
        .expect("engine://sources response");
        assert!(src_res["result"]["contents"][0]["text"]
            .as_str()
            .unwrap()
            .contains("os.wifi"));

        let matrix = handle_mcp_message(
            &json!({
                "jsonrpc": "2.0",
                "id": 5,
                "method": "tools/call",
                "params": {
                    "name": "widget_preview_states",
                    "arguments": {
                        "code": "export default function W() { return <div key='card' style={{ width: 120, height: 60, background: '#111', _hover: { background: '#222' } }}><span style={{ color: '#fff', fontSize: 16 }}>OK</span></div>; }",
                        "width": 120,
                        "height": 60
                    }
                }
            }),
            &cfg,
        )
        .expect("matrix response");
        let items = matrix["result"]["content"].as_array().unwrap();
        assert_eq!(items.len(), 4); // default, hover, active + text summary
    }
}
