//! Confined QuickJS-NG Codemode sandbox exposing a `Proxy`-backed `engine` API with
//! lazy namespace discovery, Levenshtein typo suggestions, and hard heap/CPU watchdogs.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use lightitup_daemon::{DEFAULT_PIPE_NAME, PipeClient};
use lightitup_render::{D2dHeadlessRenderer, SUPPORTED_3D_PRIMITIVES, probe_3d_gpu};
use lightitup_runtime::detect_webview2_runtime;
use lightitup_sources::{
    BuiltinCollector, fetch_http_source, list_builtin_topics, read_fs_source, read_shm_source,
    run_command_source, test_stream_source,
};
use lightitup_win::{discover_desktop_icons_host, get_desktop_wallpaper_path, list_monitors};
use rquickjs::{Context, Function, Runtime};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::preview::{DraftPreviewRequest, StateMatrixRequest, render_draft_preview, render_state_matrix};

#[derive(Debug, Clone)]
pub struct CodemodeConfig {
    pub pipe_name: String,
    pub memory_limit_bytes: usize,
    pub max_eval_ms: u64,
}

impl Default for CodemodeConfig {
    fn default() -> Self {
        Self {
            pipe_name: DEFAULT_PIPE_NAME.to_string(),
            memory_limit_bytes: 16 * 1024 * 1024,
            max_eval_ms: 1500,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CodemodeOutput {
    pub result: Value,
    pub logs: Vec<String>,
    pub eval_ms: f64,
}

const CODEMODE_PRELUDE: &str = r#"
const __logs = [];
globalThis.console = {
  log: (...a) => __logs.push(a.map(v => typeof v === "string" ? v : JSON.stringify(v)).join(" ")),
  warn: (...a) => __logs.push("[warn] " + a.map(v => typeof v === "string" ? v : JSON.stringify(v)).join(" ")),
  error: (...a) => __logs.push("[error] " + a.map(v => typeof v === "string" ? v : JSON.stringify(v)).join(" ")),
};

const __SCHEMA = {
  desktop: ["context"],
  render: ["capabilities"],
  sources: ["list", "read", "test", "push"],
  widgets: ["list", "upsert", "stage", "promote", "move", "reload", "rollback", "remove", "inspect", "previewDraft", "previewStates", "action"],
  groups: ["list", "show", "hide", "toggle", "reload"],
  hotkeys: ["list", "register", "unregister"],
  policy: ["get", "set", "approve"],
  theme: ["get", "set"],
  daemon: ["status", "editMode"],
};

function __levenshtein(a, b) {
  const m = a.length, n = b.length;
  const dp = Array.from({ length: m + 1 }, () => Array(n + 1).fill(0));
  for (let i = 0; i <= m; i++) dp[i][0] = i;
  for (let j = 0; j <= n; j++) dp[0][j] = j;
  for (let i = 1; i <= m; i++) {
    for (let j = 1; j <= n; j++) {
      const cost = a[i - 1] === b[j - 1] ? 0 : 1;
      dp[i][j] = Math.min(dp[i - 1][j] + 1, dp[i][j - 1] + 1, dp[i - 1][j - 1] + cost);
    }
  }
  return dp[m][n];
}

function __suggest(input, candidates) {
  let best = null, bestDist = 999;
  for (const c of candidates) {
    const d = __levenshtein(input.toLowerCase(), c.toLowerCase());
    if (d < bestDist) { bestDist = d; best = c; }
  }
  return bestDist <= 3 ? best : null;
}

function __makeNamespace(ns) {
  const methods = __SCHEMA[ns];
  return new Proxy({}, {
    get(_t, prop) {
      if (typeof prop !== "string") return undefined;
      if (prop === "help" || prop === "methods") return () => methods.slice();
      if (!methods.includes(prop)) {
        const hint = __suggest(prop, methods);
        const msg = hint
          ? `Unknown method engine.${ns}.${prop} — did you mean engine.${ns}.${hint}? Available: ${methods.join(", ")}`
          : `Unknown method engine.${ns}.${prop}. Available: ${methods.join(", ")}`;
        throw new Error(msg);
      }
      return (args) => {
        const raw = __host_call(ns, prop, JSON.stringify(args === undefined ? {} : args));
        const parsed = JSON.parse(raw);
        if (!parsed.ok) throw new Error(parsed.error || "host call failed");
        return parsed.result;
      };
    }
  });
}

globalThis.engine = new Proxy({}, {
  get(_t, prop) {
    if (typeof prop !== "string") return undefined;
    const namespaces = Object.keys(__SCHEMA);
    if (prop === "help" || prop === "namespaces") return () => namespaces.slice();
    if (!namespaces.includes(prop)) {
      const hint = __suggest(prop, namespaces);
      const msg = hint
        ? `Unknown namespace engine.${prop} — did you mean engine.${hint}? Available: ${namespaces.join(", ")}`
        : `Unknown namespace engine.${prop}. Available: ${namespaces.join(", ")}`;
      throw new Error(msg);
    }
    return __makeNamespace(prop);
  }
});
"#;

struct CodemodeRuntimeGuard<'a>(&'a Runtime);

impl Drop for CodemodeRuntimeGuard<'_> {
    fn drop(&mut self) {
        self.0.set_interrupt_handler(None);
        self.0.run_gc();
    }
}

/// Executes an agent-authored Codemode script in a confined QuickJS-NG sandbox.
pub fn execute_codemode(script: &str, cfg: &CodemodeConfig) -> Result<CodemodeOutput, String> {
    let start = Instant::now();
    let rt = Runtime::new().map_err(|e| format!("QuickJS runtime init failed: {e}"))?;
    rt.set_memory_limit(cfg.memory_limit_bytes);

    let timed_out = Arc::new(AtomicBool::new(false));
    let flag_clone = Arc::clone(&timed_out);
    let max_ms = cfg.max_eval_ms;
    rt.set_interrupt_handler(Some(Box::new(move || {
        if start.elapsed().as_millis() as u64 >= max_ms {
            flag_clone.store(true, Ordering::Relaxed);
            true
        } else {
            false
        }
    })));
    let _rt_guard = CodemodeRuntimeGuard(&rt);

    let pipe_name = cfg.pipe_name.clone();
    let ctx = Context::full(&rt).map_err(|e| format!("QuickJS context init failed: {e}"))?;

    let output_json: String = ctx.with(|ctx| -> Result<String, String> {
        let host_fn = Function::new(ctx.clone(), move |ns: String, method: String, args_json: String| {
            let args: Value = serde_json::from_str(&args_json).unwrap_or(Value::Null);
            let res = dispatch_host_call(&pipe_name, &ns, &method, args);
            match res {
                Ok(v) => serde_json::to_string(&json!({ "ok": true, "result": v }))
                    .unwrap_or_else(|_| r#"{"ok":false,"error":"serialization failed"}"#.into()),
                Err(err) => serde_json::to_string(&json!({ "ok": false, "error": err }))
                    .unwrap_or_else(|_| r#"{"ok":false,"error":"host error"}"#.into()),
            }
        })
        .map_err(|e| format!("failed to bind __host_call: {e}"))?;

        ctx.globals()
            .set("__host_call", host_fn)
            .map_err(|e| format!("failed to register __host_call: {e}"))?;

        ctx.eval::<(), _>(CODEMODE_PRELUDE)
            .map_err(|e| format_js_err(&ctx, e))?;

        let wrapped = format!(
            r#"(function() {{
  const __res = (function() {{
{script}
  }})();
  return JSON.stringify({{ result: __res === undefined ? null : __res, logs: __logs }});
}})()"#
        );

        let raw: String = ctx
            .eval(wrapped)
            .map_err(|e| format_js_err(&ctx, e))?;
        Ok(raw)
    })?;

    if timed_out.load(Ordering::Relaxed) {
        return Err(format!(
            "codemode script aborted: exceeded {} ms execution budget",
            cfg.max_eval_ms
        ));
    }

    let parsed: Value =
        serde_json::from_str(&output_json).map_err(|e| format!("invalid codemode result: {e}"))?;
    let logs = parsed
        .get("logs")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(ToString::to_string))
                .collect()
        })
        .unwrap_or_default();

    Ok(CodemodeOutput {
        result: parsed.get("result").cloned().unwrap_or(Value::Null),
        logs,
        eval_ms: start.elapsed().as_secs_f64() * 1000.0,
    })
}

fn format_js_err(ctx: &rquickjs::Ctx<'_>, err: rquickjs::Error) -> String {
    let exc = ctx.catch();
    if let Some(obj) = exc.as_object() {
        let msg: Option<String> = obj.get("message").ok();
        let stack: Option<String> = obj.get("stack").ok();
        if let Some(m) = msg {
            return match stack {
                Some(s) if !s.trim().is_empty() => format!("{m}\n{s}"),
                _ => m,
            };
        }
    } else if let Some(s) = exc.as_string()
        && let Ok(text) = s.to_string()
    {
        return text;
    }
    err.to_string()
}

pub fn build_desktop_context(pipe_name: &str) -> Value {
    let monitors = list_monitors().unwrap_or_default();
    let host = discover_desktop_icons_host();
    let wallpaper_path = get_desktop_wallpaper_path();
    let wallpaper_palette = wallpaper_path.as_deref().and_then(|wp| {
        let mon = monitors.first()?;
        let renderer = D2dHeadlessRenderer::new().ok()?;
        renderer.extract_wallpaper_palette(wp, &mon.work_area, &mon.bounds)
    });
    let active_widgets = PipeClient::new(pipe_name)
        .call_blocking("widget.list", json!({}))
        .unwrap_or_else(|_| json!([]));
    json!({
        "desktopHost": host,
        "wallpaperPath": wallpaper_path,
        "wallpaperPalette": wallpaper_palette,
        "gpu3d": probe_3d_gpu(),
        "webview2": detect_webview2_runtime(),
        "monitors": monitors,
        "activeWidgets": active_widgets,
    })
}

fn dispatch_host_call(
    pipe_name: &str,
    ns: &str,
    method: &str,
    args: Value,
) -> Result<Value, String> {
    match (ns, method) {
        ("desktop", "context") => Ok(build_desktop_context(pipe_name)),
        ("render", "capabilities") => Ok(json!({
            "canvas2d": ["rect", "roundRect", "line", "circle", "arc", "bars", "text", "sparkline", "radialGlow"],
            "text": { "textShadow": true, "privateFonts": true },
            "compositing": "backdropBlur blurs the desktop wallpaper behind the window (not sibling <canvas3d> nodes); for 2D readouts over full-bleed 3D or transparent wallpapers, prefer frameless typography with textShadow in open negative space or a side-by-side split card.",
            "builtinActions": [
                "audio.set_volume", "audio.adjust_volume", "audio.toggle_mute",
                "display.set_brightness", "display.adjust_brightness",
                "media.play_pause", "media.next", "media.prev",
                "os.wifi_toggle", "os.wifi_set", "os.bluetooth_toggle", "os.bluetooth_set",
                "os.clipboard_set", "os.launch", "os.empty_recycle_bin", "os.lock"
            ],
            "canvas3d": canvas3d_capabilities(),
        })),
        ("sources", "list") => {
            serde_json::to_value(list_builtin_topics()).map_err(|e| e.to_string())
        }
        ("sources", "read") => {
            let topic = args
                .as_str()
                .or_else(|| args.get("topic").and_then(|v| v.as_str()))
                .ok_or("sources.read expects a topic string or { topic }")?;
            let mut collector = BuiltinCollector::new();
            serde_json::to_value(collector.read(topic)).map_err(|e| e.to_string())
        }
        ("sources", "test") => {
            let kind = args
                .get("kind")
                .and_then(|v| v.as_str())
                .unwrap_or("builtin");
            let env = match kind {
                "fs" => {
                    let path = args
                        .get("path")
                        .and_then(|v| v.as_str())
                        .ok_or("sources.test(fs) requires `path`")?;
                    let parser = args
                        .get("parser")
                        .and_then(|v| v.as_str())
                        .unwrap_or("raw");
                    read_fs_source("fs-test", path, parser, None)
                }
                "http" => {
                    let url = args
                        .get("url")
                        .and_then(|v| v.as_str())
                        .ok_or("sources.test(http) requires `url`")?;
                    let method = args
                        .get("method")
                        .and_then(|v| v.as_str())
                        .unwrap_or("GET");
                    let parser = args.get("parser").and_then(|v| v.as_str());
                    fetch_http_source("http-test", url, method, &BTreeMap::new(), parser)
                }
                "shm" => {
                    let name = args
                        .get("name")
                        .and_then(|v| v.as_str())
                        .ok_or("sources.test(shm) requires `name`")?;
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
                        .ok_or("sources.test(command) requires string[] `cmd`")?;
                    let parser = args.get("parser").and_then(|v| v.as_str()).unwrap_or("raw");
                    run_command_source("cmd-test", &argv, parser, None, 4000)
                }
                "stream" => {
                    let url = args
                        .get("url")
                        .and_then(|v| v.as_str())
                        .ok_or("sources.test(stream) requires `url`")?;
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
            serde_json::to_value(env).map_err(|e| e.to_string())
        }
        ("sources", "push") => PipeClient::new(pipe_name)
            .call_blocking("data.push", args)
            .map_err(|e| e.to_string()),
        ("widgets", "previewDraft") => {
            let req: DraftPreviewRequest =
                serde_json::from_value(args).map_err(|e| format!("invalid previewDraft args: {e}"))?;
            let (report, _) = render_draft_preview(&req)?;
            serde_json::to_value(report).map_err(|e| e.to_string())
        }
        ("widgets", "previewStates") => {
            let req: StateMatrixRequest =
                serde_json::from_value(args).map_err(|e| format!("invalid previewStates args: {e}"))?;
            let (report, _) = render_state_matrix(&req)?;
            serde_json::to_value(report).map_err(|e| e.to_string())
        }
        ("widgets", "list") => PipeClient::new(pipe_name)
            .call_blocking("widget.list", json!({}))
            .map_err(|e| e.to_string()),
        ("widgets", "upsert") => PipeClient::new(pipe_name)
            .call_blocking("widget.upsert", args)
            .map_err(|e| e.to_string()),
        ("widgets", "stage") => PipeClient::new(pipe_name)
            .call_blocking("widget.stage", args)
            .map_err(|e| e.to_string()),
        ("widgets", "promote") => PipeClient::new(pipe_name)
            .call_blocking("widget.promote", args)
            .map_err(|e| e.to_string()),
        ("hotkeys", "list") => PipeClient::new(pipe_name)
            .call_blocking("hotkey.list", json!({}))
            .map_err(|e| e.to_string()),
        ("hotkeys", "register") => PipeClient::new(pipe_name)
            .call_blocking("hotkey.register", args)
            .map_err(|e| e.to_string()),
        ("hotkeys", "unregister") => PipeClient::new(pipe_name)
            .call_blocking("hotkey.unregister", args)
            .map_err(|e| e.to_string()),
        ("widgets", "move") => PipeClient::new(pipe_name)
            .call_blocking("widget.move", args)
            .map_err(|e| e.to_string()),
        ("widgets", "reload") => PipeClient::new(pipe_name)
            .call_blocking("widget.reload", args)
            .map_err(|e| e.to_string()),
        ("widgets", "rollback") => PipeClient::new(pipe_name)
            .call_blocking("widget.rollback", args)
            .map_err(|e| e.to_string()),
        ("widgets", "remove") => PipeClient::new(pipe_name)
            .call_blocking("widget.remove", args)
            .map_err(|e| e.to_string()),
        ("widgets", "inspect") => PipeClient::new(pipe_name)
            .call_blocking("widget.inspect", args)
            .map_err(|e| e.to_string()),
        ("widgets", "action") => PipeClient::new(pipe_name)
            .call_blocking("widget.action", args)
            .map_err(|e| e.to_string()),
        ("groups", "list") => PipeClient::new(pipe_name)
            .call_blocking("group.list", json!({}))
            .map_err(|e| e.to_string()),
        ("groups", "show") => PipeClient::new(pipe_name)
            .call_blocking("group.show", args)
            .map_err(|e| e.to_string()),
        ("groups", "hide") => PipeClient::new(pipe_name)
            .call_blocking("group.hide", args)
            .map_err(|e| e.to_string()),
        ("groups", "toggle") => PipeClient::new(pipe_name)
            .call_blocking("group.toggle", args)
            .map_err(|e| e.to_string()),
        ("groups", "reload") => PipeClient::new(pipe_name)
            .call_blocking("group.reload", args)
            .map_err(|e| e.to_string()),
        ("policy", "get") => PipeClient::new(pipe_name)
            .call_blocking("policy.get", json!({}))
            .map_err(|e| e.to_string()),
        ("policy", "set") => PipeClient::new(pipe_name)
            .call_blocking("policy.set", args)
            .map_err(|e| e.to_string()),
        ("policy", "approve") => PipeClient::new(pipe_name)
            .call_blocking("policy.approve", args)
            .map_err(|e| e.to_string()),
        ("theme", "get") => PipeClient::new(pipe_name)
            .call_blocking("theme.get", json!({}))
            .map_err(|e| e.to_string()),
        ("theme", "set") => PipeClient::new(pipe_name)
            .call_blocking("theme.set", args)
            .map_err(|e| e.to_string()),
        ("daemon", "status") => PipeClient::new(pipe_name)
            .call_blocking("daemon.status", json!({}))
            .map_err(|e| e.to_string()),
        ("daemon", "editMode") => PipeClient::new(pipe_name)
            .call_blocking("daemon.edit_mode", args)
            .map_err(|e| e.to_string()),
        _ => Err(format!("unsupported host call `{ns}.{method}`")),
    }
}


/// 3D capabilities shared by Codemode `render.capabilities` and the MCP `render_capabilities` tool.
pub(crate) fn canvas3d_capabilities() -> Value {
    json!({
        "gpu": probe_3d_gpu(),
        "tags": ["canvas3d", "scene3d", "shader", "camera", "light", "mesh"],
        "primitives": SUPPORTED_3D_PRIMITIVES,
        "ctx": ["camera", "light", "ambient", "clear", "mesh", "box", "sphere", "icosphere", "torus", "cylinder", "cone",
                "octahedron", "plane", "ring", "geometry", "model", "instances", "group", "environment", "fog", "bloom",
                "toneMapping", "exposure", "shader", "pixelToWorld", "worldPerPixel"],
        "material": "three.js MeshStandardMaterial names: color, metalness, roughness, emissive, emissiveIntensity, opacity, side, map, normalMap, roughnessMap, metalnessMap, emissiveMap, aoMap, wgsl, uniforms",
        "segments": "cylinder/cone/torus/ring 3..=256, sphere 4..=256 (low-poly faceted shapes supported), icosphere subdivisions 0..=5",
        "lights": "directional | point | spot | hemisphere | ambient (physical units, three.js r155+); castShadow on <=2 directional/spot",
        "surfaceHook": "fn surface(s: SurfaceIn) -> Surface { var o = default_surface(s); /* edit */ return o; } (fbm2/fbm3/simplex2/3 are in [-1,1]; remap n*0.5+0.5 for [0,1])",
        "skyHook": "fn sky(dir: vec3f) -> vec3f",
        "assets": "asset://... (under assets/) or data: URIs; textures PNG/JPG, environments .hdr/PNG/JPG, models .glb/.gltf (static)",
        "wgslUniforms": "LightItUpUniforms { resolution_time: vec4(w, h, time, aspect), params0, params1, fft: array<vec4<f32>, 4>, fft_band(idx) } (fullscreen <shader> only)",
        "guide": "lightitup://sdk/guide.md (3D section: hook contracts, math library, diagnostics)",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn executes_multi_step_codemode_script_with_preview() {
        let script = r##"
          const ctx = engine.desktop.context();
          const now = engine.sources.read("system.time");
          const draft = engine.widgets.previewDraft({
            code: `export default function Test() { return <div style={{ width: 160, height: 60, background: "#141413" }}><span style={{ color: "#fff", fontSize: 18 }}>Hello</span></div>; }`,
            width: 160,
            height: 60
          });
          console.log("rendered", draft.width, draft.height);
          return {
            monitors: ctx.monitors.length,
            hasIso: typeof now.data.iso === "string",
            width: draft.width,
            height: draft.height,
            clipped: draft.tree.clippedNodes.length
          };
        "##;

        let out = execute_codemode(script, &CodemodeConfig::default()).expect("codemode should pass");
        assert!(out.result["monitors"].as_u64().unwrap_or(0) >= 1);
        assert_eq!(out.result["hasIso"], true);
        assert_eq!(out.result["width"], 160);
        assert_eq!(out.result["height"], 60);
        assert_eq!(out.result["clipped"], 0);
        assert_eq!(out.logs, vec!["rendered 160 60"]);
    }

    #[test]
    fn proxy_suggests_typo_corrections() {
        let err = execute_codemode("return engine.widgts.list();", &CodemodeConfig::default())
            .expect_err("typo should error with suggestion");
        assert!(err.contains("engine.widgets"), "unexpected error: {err}");
    }

    #[test]
    fn watchdog_aborts_infinite_loop_in_codemode() {
        let cfg = CodemodeConfig {
            max_eval_ms: 80,
            ..Default::default()
        };
        let err = execute_codemode("while (true) {}", &cfg)
            .expect_err("infinite loop should be interrupted");
        assert!(
            err.to_lowercase().contains("interrupted") || err.to_lowercase().contains("budget"),
            "unexpected error: {err}"
        );
    }
}
