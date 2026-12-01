//! Loopback-only HTTP Widget Showcase & Live 2D+3D Playground server (`127.0.0.1`),
//! serving the embedded/disk `showcase/index.html` along with live daemon inspection, widget
//! deployment controls, sensor snapshots, and inline 2D+3D TSX headless preview APIs.

use std::collections::BTreeMap;
use std::fs;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use lightitup_protocol::{RuntimeKind, WidgetManifest};
use lightitup_render::{D2dHeadlessRenderer, compute_layout, probe_3d_gpu, resolve_widget_assets};
use lightitup_runtime::{JsRenderConfig, render_js_widget};
use lightitup_sources::{
    BuiltinCollector, TopicBus, encode_b64, evaluate_source_spec, is_builtin_topic,
    list_builtin_topics,
};
use lightitup_win::{discover_desktop_icons_host, get_desktop_wallpaper_path, list_monitors};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::{Mutex, watch};
use tracing::info;

use crate::DaemonError;
use crate::engine::EngineCore;
use crate::policy::is_loopback_http_origin;

const EMBEDDED_SHOWCASE_HTML: &str = include_str!("../../../showcase/index.html");

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShowcaseExampleInfo {
    pub id: String,
    pub name: String,
    pub dir: String,
    pub runtime: RuntimeKind,
    pub width: f32,
    pub height: f32,
    pub groups: Vec<String>,
    pub sources: Vec<String>,
    pub has3d: bool,
    pub preview_url: String,
    pub is_live: bool,
    pub live_status: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct ShowcaseDraftReq {
    dir: Option<String>,
    code: Option<String>,
    width: Option<f32>,
    height: Option<f32>,
    mocks: BTreeMap<String, Value>,
    theme: BTreeMap<String, Value>,
}

/// Binds a strictly loopback HTTP listener for the Showcase UI, falling back to `:0` if the
/// preferred port is already in use.
pub(crate) async fn bind_showcase_listener(preferred: SocketAddr) -> Result<(TcpListener, String), DaemonError> {
    if !preferred.ip().is_loopback() {
        return Err(DaemonError::Ipc(
            "showcase HTTP server refuses non-loopback bind addresses (use 127.0.0.1)".into(),
        ));
    }
    let listener = match TcpListener::bind(preferred).await {
        Ok(l) => l,
        Err(_) => {
            let fallback = SocketAddr::new(preferred.ip(), 0);
            TcpListener::bind(fallback)
                .await
                .map_err(|e| DaemonError::Ipc(format!("failed to bind showcase server: {e}")))?
        }
    };
    let actual = listener
        .local_addr()
        .map_err(|e| DaemonError::Ipc(format!("failed to query showcase addr: {e}")))?;
    Ok((listener, format!("http://{actual}")))
}

/// Serves the Widget Showcase web UI & JSON API until `shutdown_rx` signals `true`.
pub(crate) async fn serve_showcase_http(
    listener: TcpListener,
    core: Arc<Mutex<EngineCore>>,
    mut shutdown_rx: watch::Receiver<bool>,
) -> Result<(), DaemonError> {
    if let Ok(addr) = listener.local_addr() {
        info!("LightItUp Widget Showcase serving at http://{addr}/");
    }

    loop {
        tokio::select! {
            _ = shutdown_rx.changed() => {
                if *shutdown_rx.borrow() {
                    break;
                }
            }
            accepted = listener.accept() => {
                let Ok((mut socket, _)) = accepted else {
                    break;
                };
                let core = Arc::clone(&core);
                tokio::spawn(async move {
                    let Some((method, target, headers, body)) = read_http_request(&mut socket).await else {
                        return;
                    };
                    if method.eq_ignore_ascii_case("POST")
                        && !origin_is_loopback(headers.get("origin").map(String::as_str))
                    {
                        let _ = write_http_bytes(
                            &mut socket,
                            "403 Forbidden",
                            "application/json; charset=utf-8",
                            br#"{"error":"external Origin rejected"}"#,
                        )
                        .await;
                        return;
                    }

                    let (status, content_type, payload) =
                        route_showcase_request(&method, &target, &body, core).await;
                    let _ = write_http_bytes(&mut socket, status, content_type, &payload).await;
                });
            }
        }
    }
    Ok(())
}

fn origin_is_loopback(origin: Option<&str>) -> bool {
    let Some(val) = origin else {
        return true;
    };
    // Strict Origin header: authority only, http(s), no userinfo/path/query/fragment.
    is_loopback_http_origin(val)
}

async fn read_http_request(
    socket: &mut tokio::net::TcpStream,
) -> Option<(String, String, BTreeMap<String, String>, Vec<u8>)> {
    let mut buf = Vec::with_capacity(4096);
    let mut chunk = [0u8; 4096];
    let header_end;
    loop {
        let n = socket.read(&mut chunk).await.ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            header_end = pos + 4;
            break;
        }
        if buf.len() > 64 * 1024 {
            return None;
        }
    }

    let head = String::from_utf8_lossy(&buf[..header_end - 4]);
    let mut lines = head.lines();
    let req_line = lines.next()?;
    let mut parts = req_line.split_whitespace();
    let method = parts.next()?.to_string();
    let target = parts.next()?.to_string();

    let mut headers = BTreeMap::new();
    let mut content_len = 0usize;
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim().to_string();
            if key == "content-length" {
                content_len = val.parse::<usize>().unwrap_or(0).min(2 * 1024 * 1024);
            }
            headers.insert(key, val);
        }
    }

    while buf.len() < header_end + content_len {
        let n = socket.read(&mut chunk).await.ok()?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
    }
    let body_end = (header_end + content_len).min(buf.len());
    Some((method, target, headers, buf[header_end..body_end].to_vec()))
}

async fn write_http_bytes(
    socket: &mut tokio::net::TcpStream,
    status: &str,
    content_type: &str,
    body: &[u8],
) -> std::io::Result<()> {
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    socket.write_all(header.as_bytes()).await?;
    socket.write_all(body).await
}

fn find_examples_dir() -> Option<PathBuf> {
    let mut roots = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        let mut cur = Some(cwd.as_path());
        while let Some(p) = cur {
            roots.push(p.to_path_buf());
            cur = p.parent();
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        let mut cur = exe.parent();
        while let Some(p) = cur {
            roots.push(p.to_path_buf());
            cur = p.parent();
        }
    }
    for root in roots {
        let cand = root.join("examples");
        if cand.is_dir() && cand.join("atelier-desk").join("widget.toml").is_file() {
            return Some(cand);
        }
    }
    None
}

fn find_showcase_html_on_disk() -> Option<Vec<u8>> {
    let ex = find_examples_dir()?;
    let html = ex.parent()?.join("showcase").join("index.html");
    fs::read(html).ok()
}

fn is_safe_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn discover_examples(live_map: &BTreeMap<String, String>) -> Vec<ShowcaseExampleInfo> {
    let Some(ex_dir) = find_examples_dir() else {
        return Vec::new();
    };
    let Ok(entries) = fs::read_dir(&ex_dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for ent in entries.flatten() {
        let dir = ent.path();
        if !dir.is_dir() {
            continue;
        }
        if dir
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|n| n.starts_with("eval-"))
        {
            continue;
        }
        let manifest_path = dir.join("widget.toml");
        let Ok(raw) = fs::read_to_string(&manifest_path) else {
            continue;
        };
        let Ok(manifest) = WidgetManifest::from_toml_str(&raw) else {
            continue;
        };
        let entry_src = fs::read_to_string(dir.join(&manifest.entry)).unwrap_or_default();
        let has3d = entry_src.contains("<canvas3d")
            || entry_src.contains("<scene3d")
            || entry_src.contains("<shader");
        let id = manifest.id.clone();
        let live_status = live_map.get(&id).cloned();
        let is_live = live_status.is_some();
        out.push(ShowcaseExampleInfo {
            preview_url: format!("/api/examples/{id}/preview.png"),
            id,
            name: manifest.name,
            dir: dir.to_string_lossy().into_owned(),
            runtime: manifest.runtime,
            width: manifest.window.width,
            height: manifest.window.height,
            groups: manifest.groups,
            sources: manifest.permissions.sources,
            has3d,
            is_live,
            live_status,
        });
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

async fn route_showcase_request(
    method: &str,
    target: &str,
    body: &[u8],
    core: Arc<Mutex<EngineCore>>,
) -> (&'static str, &'static str, Vec<u8>) {
    let path = target.split_once('?').map(|(p, _)| p).unwrap_or(target);

    if method.eq_ignore_ascii_case("GET") && (path == "/" || path == "/index.html") {
        let html = find_showcase_html_on_disk().unwrap_or_else(|| EMBEDDED_SHOWCASE_HTML.as_bytes().to_vec());
        return ("200 OK", "text/html; charset=utf-8", html);
    }

    if method.eq_ignore_ascii_case("GET") && path == "/api/overview" {
        let (daemon_status, live_widgets, live_map) = {
            let guard = core.lock().await;
            let live_widgets = guard.widget_summaries();
            let mut map = BTreeMap::new();
            for w in &live_widgets {
                map.insert(w.id.clone(), w.status.clone());
            }
            (guard.status_report(), live_widgets, map)
        };
        let monitors = list_monitors().unwrap_or_default();
        let desktop_host = discover_desktop_icons_host();
        let wallpaper_path = get_desktop_wallpaper_path();
        let wallpaper_palette = wallpaper_path.as_deref().and_then(|wp| {
            let mon = monitors.first()?;
            let renderer = D2dHeadlessRenderer::new().ok()?;
            renderer.extract_wallpaper_palette(wp, &mon.work_area, &mon.bounds)
        });
        let gpu3d = probe_3d_gpu();
        let examples = discover_examples(&live_map);
        let payload = json!({
            "daemonStatus": daemon_status,
            "desktopContext": {
                "desktopHost": desktop_host,
                "wallpaperPath": wallpaper_path,
                "wallpaperPalette": wallpaper_palette,
                "monitors": monitors,
            },
            "gpu3d": gpu3d,
            "sensorsCount": list_builtin_topics().len(),
            "liveWidgets": live_widgets,
            "examples": examples,
        });
        return json_ok(payload);
    }

    if method.eq_ignore_ascii_case("GET") && path == "/api/sensors" {
        let mut collector = BuiltinCollector::new();
        let topics = [
            "system.time",
            "system.cpu",
            "system.memory",
            "system.gpu",
            "audio.volume",
            "media.now_playing",
            "os.wifi",
            "os.bluetooth",
        ];
        let mut map = serde_json::Map::new();
        for t in topics {
            map.insert(t.to_string(), serde_json::to_value(collector.read(t)).unwrap_or(Value::Null));
        }
        return json_ok(Value::Object(map));
    }

    if method.eq_ignore_ascii_case("GET")
        && let Some(rest) = path.strip_prefix("/api/examples/")
        && let Some(id) = rest.strip_suffix("/preview.png")
    {
        if !is_safe_id(id) {
            return json_err("400 Bad Request", "invalid example widget id");
        }
        let Some(ex_dir) = find_examples_dir() else {
            return json_err("404 Not Found", "examples directory not found");
        };
        let dir = ex_dir.join(id);
        let preview_file = dir.join("preview.png");
        if let Ok(bytes) = fs::read(&preview_file) {
            return ("200 OK", "image/png", bytes);
        }
        return match render_bundle_preview_png(&dir) {
            Ok(bytes) => ("200 OK", "image/png", bytes),
            Err(e) => json_err("500 Internal Server Error", &e),
        };
    }

    if method.eq_ignore_ascii_case("GET")
        && let Some(rest) = path.strip_prefix("/api/widgets/")
        && let Some(id) = rest.strip_suffix("/live.png")
    {
        if !is_safe_id(id) {
            return json_err("400 Bad Request", "invalid widget id");
        }
        let png_res = EngineCore::capture_live_png(&core, id).await;
        return match png_res {
            Ok(bytes) => ("200 OK", "image/png", bytes),
            Err(e) => json_err("404 Not Found", &e),
        };
    }

    if method.eq_ignore_ascii_case("POST") {
        let parsed: Value = match serde_json::from_slice(body) {
            Ok(v) => v,
            Err(e) => return json_err("400 Bad Request", &format!("invalid JSON: {e}")),
        };
        match path {
            "/api/widgets/upsert" => {
                let Some(dir) = parsed.get("dir").and_then(|v| v.as_str()) else {
                    return json_err("400 Bad Request", "missing `dir`");
                };
                let mut guard = core.lock().await;
                return match guard.upsert_widget(dir, None).await {
                    Ok(s) => json_ok(json!(s)),
                    Err(e) => json_err("400 Bad Request", &e),
                };
            }
            "/api/widgets/stage" => {
                let Some(dir) = parsed.get("dir").and_then(|v| v.as_str()) else {
                    return json_err("400 Bad Request", "missing `dir`");
                };
                let mut guard = core.lock().await;
                return match guard.stage_widget(dir).await {
                    Ok(s) => json_ok(json!(s)),
                    Err(e) => json_err("400 Bad Request", &e),
                };
            }
            "/api/widgets/promote" => {
                let Some(wid) = parsed.get("id").and_then(|v| v.as_str()) else {
                    return json_err("400 Bad Request", "missing `id`");
                };
                let mut guard = core.lock().await;
                return match guard.promote_widget(wid).await {
                    Ok(s) => json_ok(json!(s)),
                    Err(e) => json_err("400 Bad Request", &e),
                };
            }
            "/api/widgets/reload" => {
                let Some(wid) = parsed.get("id").and_then(|v| v.as_str()) else {
                    return json_err("400 Bad Request", "missing `id`");
                };
                let mut guard = core.lock().await;
                return match guard.reload_widget(wid).await {
                    Ok(s) => json_ok(json!(s)),
                    Err(e) => json_err("400 Bad Request", &e),
                };
            }
            "/api/widgets/remove" => {
                let Some(wid) = parsed.get("id").and_then(|v| v.as_str()) else {
                    return json_err("400 Bad Request", "missing `id`");
                };
                let mut guard = core.lock().await;
                let removed = guard.remove_widget(wid);
                return json_ok(json!({ "id": wid, "removed": removed }));
            }
            "/api/theme" => {
                let Some(obj) = parsed.as_object() else {
                    return json_err("400 Bad Request", "expected JSON object");
                };
                let mut guard = core.lock().await;
                let updated = guard.apply_theme_tokens(obj);
                return json_ok(Value::Object(updated));
            }
            "/api/preview/draft" => {
                let Ok(req) = serde_json::from_value::<ShowcaseDraftReq>(parsed) else {
                    return json_err("400 Bad Request", "invalid draft payload");
                };
                return match render_draft_json(&req) {
                    Ok(val) => json_ok(val),
                    Err(e) => json_err("400 Bad Request", &e),
                };
            }
            _ => {}
        }
    }

    json_err("404 Not Found", "unknown showcase route")
}

fn json_ok(val: Value) -> (&'static str, &'static str, Vec<u8>) {
    (
        "200 OK",
        "application/json; charset=utf-8",
        serde_json::to_vec(&val).unwrap_or_default(),
    )
}

fn json_err(status: &'static str, msg: &str) -> (&'static str, &'static str, Vec<u8>) {
    (
        status,
        "application/json; charset=utf-8",
        serde_json::to_vec(&json!({ "error": msg })).unwrap_or_default(),
    )
}

fn render_bundle_preview_png(dir: &Path) -> Result<Vec<u8>, String> {
    let manifest_raw = fs::read_to_string(dir.join("widget.toml"))
        .map_err(|e| format!("failed to read `{}`: {e}", dir.display()))?;
    let manifest = WidgetManifest::from_toml_str(&manifest_raw).map_err(|e| e.to_string())?;
    let src = fs::read_to_string(dir.join(&manifest.entry)).map_err(|e| e.to_string())?;
    let mut bus = TopicBus::new();
    let mut collector = BuiltinCollector::new();
    for s in &manifest.sources {
        bus.publish(evaluate_source_spec(s, &mut collector, Some(dir)));
    }
    for perm in &manifest.permissions.sources {
        if bus.get_data(perm).is_none() && is_builtin_topic(perm) {
            bus.publish(collector.read(perm));
        }
    }
    let data_map = bus.snapshot_data_map();
    let out = render_js_widget(
        &src,
        &data_map,
        &json!({}),
        &json!({}),
        &JsRenderConfig {
            entry_name: manifest.entry.clone(),
            ..Default::default()
        },
    )
    .map_err(|e| e.to_string())?;
    let renderer = D2dHeadlessRenderer::new().map_err(|e| e.to_string())?;
    let mut tree = out.tree;
    let _ = resolve_widget_assets(&mut tree, Some(dir));
    let layout = compute_layout(
        &tree,
        manifest.window.width,
        manifest.window.height,
        &renderer,
    )
    .map_err(|e| e.to_string())?;
    renderer.render_to_png(&layout).map_err(|e| e.to_string())
}

fn render_draft_json(req: &ShowcaseDraftReq) -> Result<Value, String> {
    let mut bus = TopicBus::new();
    let mut collector = BuiltinCollector::new();
    for topic in [
        "system.time",
        "system.cpu",
        "system.memory",
        "system.gpu",
        "audio.volume",
        "audio.fft",
        "media.now_playing",
        "os.wifi",
        "os.bluetooth",
    ] {
        if !req.mocks.contains_key(topic) {
            bus.publish(collector.read(topic));
        }
    }
    for (k, v) in &req.mocks {
        bus.set_mock(k.clone(), v.clone());
    }

    let (widget_id, entry_name, code, vw, vh) = if let Some(dir_str) = &req.dir {
        let dir = Path::new(dir_str);
        let raw = fs::read_to_string(dir.join("widget.toml")).map_err(|e| e.to_string())?;
        let manifest = WidgetManifest::from_toml_str(&raw).map_err(|e| e.to_string())?;
        let code = match &req.code {
            Some(c) => c.clone(),
            None => fs::read_to_string(dir.join(&manifest.entry)).map_err(|e| e.to_string())?,
        };
        (
            manifest.id,
            manifest.entry,
            code,
            req.width.unwrap_or(manifest.window.width),
            req.height.unwrap_or(manifest.window.height),
        )
    } else if let Some(c) = &req.code {
        (
            "showcase-draft".to_string(),
            "draft.tsx".to_string(),
            c.clone(),
            req.width.unwrap_or(320.0),
            req.height.unwrap_or(200.0),
        )
    } else {
        return Err("provide `code` or `dir` for draft preview".into());
    };

    let theme_val = Value::Object(
        req.theme
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
    );
    let data_map = bus.snapshot_data_map();
    let js_out = render_js_widget(
        &code,
        &data_map,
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
    let mut tree = js_out.tree;
    let mut diagnostics = resolve_widget_assets(&mut tree, req.dir.as_deref().map(Path::new));
    let layout = compute_layout(&tree, vw, vh, &renderer).map_err(|e| e.to_string())?;
    let width = layout.width.ceil().max(1.0) as u32;
    let height = layout.height.ceil().max(1.0) as u32;
    let png = renderer.render_to_png(&layout).map_err(|e| e.to_string())?;
    let render_ms = render_start.elapsed().as_secs_f64() * 1000.0;
    diagnostics.extend(renderer.take_diagnostics());

    Ok(json!({
        "widgetId": widget_id,
        "width": width,
        "height": height,
        "jsEvalMs": js_out.eval_ms,
        "renderMs": render_ms,
        "jsMemoryBytes": js_out.js_memory_bytes,
        "clippedNodes": layout.report.clipped_nodes,
        "zeroSizedNodes": layout.report.zero_sized_nodes,
        "warnings": layout.report.warnings,
        "diagnostics": diagnostics,
        "stats3d": renderer.take_stats3d(),
        "consoleLogs": js_out.console_logs,
        "pngBase64": encode_b64(&png),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn showcase_draft_endpoint_renders_2d_and_3d_canvas_and_blocks_external_origin() {
        let _heavy = crate::HEAVY_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        assert!(!origin_is_loopback(Some("https://evil.example")));
        assert!(origin_is_loopback(Some("http://127.0.0.1:7780")));
        assert!(origin_is_loopback(None));

        let tsx = r##"
export default function ShowcaseDraft3D() {
  return (
    <div style={{ width: 160, height: 120, background: "rgba(20,20,19,0.8)", padding: 10, borderRadius: 12 }}>
      <canvas3d
        width={140}
        height={100}
        draw={(ctx) => {
          ctx.torus({ color: "#ff5a36", metallic: 0.7 });
        }}
      />
    </div>
  );
}
"##;
        let out = render_draft_json(&ShowcaseDraftReq {
            code: Some(tsx.into()),
            width: Some(160.0),
            height: Some(120.0),
            ..Default::default()
        })
        .expect("3d showcase draft preview should render");
        assert_eq!(out["width"], 160);
        assert_eq!(out["height"], 120);
        assert!(out["pngBase64"].as_str().unwrap_or("").len() > 200);
        assert_eq!(out["clippedNodes"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn origin_is_loopback_rejects_lookalike_authorities() {
        assert!(!origin_is_loopback(Some("http://localhost.attacker.com")));
        assert!(!origin_is_loopback(Some("http://127.0.0.1.attacker.com")));
        assert!(!origin_is_loopback(Some("http://127.0.0.1.nip.io")));
        assert!(!origin_is_loopback(Some("https://evil.example")));
        assert!(!origin_is_loopback(Some("http://[::1].attacker.com")));
        assert!(!origin_is_loopback(Some("http://[::1]evil.com")));
        assert!(!origin_is_loopback(Some("http://[::1")));
        assert!(!origin_is_loopback(Some("http://evil.com\\@localhost")));
        assert!(!origin_is_loopback(Some("http://localhost:evil.com")));
        assert!(!origin_is_loopback(Some("http://localhost:7777/path")));
        assert!(!origin_is_loopback(Some("http://localhost:7777?x=1")));
        assert!(!origin_is_loopback(Some("http://localhost:7777#frag")));
        assert!(!origin_is_loopback(Some("http://user@localhost:7777")));
        assert!(!origin_is_loopback(Some("javascript://localhost")));
        assert!(!origin_is_loopback(Some("localhost")));
        assert!(origin_is_loopback(Some("http://127.0.0.1:7780")));
        assert!(origin_is_loopback(Some("http://localhost:7780")));
        assert!(origin_is_loopback(Some("https://localhost:7780")));
        assert!(origin_is_loopback(Some("http://[::1]:7780")));
        assert!(origin_is_loopback(None));
    }

    #[test]
    fn discover_examples_includes_curated_widgets_and_excludes_eval_archives() {
        let examples = discover_examples(&BTreeMap::new());
        let ids: Vec<&str> = examples.iter().map(|e| e.id.as_str()).collect();
        assert!(
            !ids.iter().any(|id| id.starts_with("eval-")),
            "eval-* benchmark archives must be excluded from showcase discovery: {ids:?}"
        );
        for expected in [
            "atelier-desk",
            "lunar-observatory",
            "media-pill",
            "minimal-clock",
            "mist-suite",
            "orbital-3d",
            "python-monitor",
            "shader-aurora",
        ] {
            assert!(
                ids.contains(&expected),
                "expected curated widget `{expected}` in showcase examples, got: {ids:?}"
            );
        }
    }

    #[test]
    fn showcase_embedded_html_presets_render_cleanly() {
        let _heavy = crate::HEAVY_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut rest = EMBEDDED_SHOWCASE_HTML;
        let mut presets = Vec::new();
        while let Some(pos) = rest.find("<script type=\"text/plain\" id=\"preset-") {
            let tag_and_after = &rest[pos..];
            let Some(gt) = tag_and_after.find('>') else {
                break;
            };
            let open_tag = &tag_and_after[..gt];
            let after_open = &tag_and_after[gt + 1..];
            let Some(end) = after_open.find("</script>") else {
                break;
            };
            let code = &after_open[..end];
            let extract_attr = |name: &str| -> Option<String> {
                let needle = format!("{name}=\"");
                let start = open_tag.find(&needle)? + needle.len();
                let tail = &open_tag[start..];
                let q = tail.find('"')?;
                Some(tail[..q].to_string())
            };
            let id = extract_attr("id").unwrap_or_default();
            let w: f32 = extract_attr("data-w").and_then(|s| s.parse().ok()).unwrap_or(360.0);
            let h: f32 = extract_attr("data-h").and_then(|s| s.parse().ok()).unwrap_or(200.0);
            presets.push((id, w, h, code.to_string()));
            rest = &after_open[end + "</script>".len()..];
        }

        assert!(
            presets.len() >= 4,
            "expected at least 4 embedded showcase presets, found {}",
            presets.len()
        );
        for (id, w, h, code) in presets {
            let out = render_draft_json(&ShowcaseDraftReq {
                code: Some(code),
                width: Some(w),
                height: Some(h),
                ..Default::default()
            })
            .unwrap_or_else(|e| panic!("preset `{id}` failed to render: {e}"));
            assert!(
                out["pngBase64"].as_str().unwrap_or("").len() > 200,
                "preset `{id}` returned empty PNG"
            );
            let clipped = out["clippedNodes"].as_array().unwrap();
            assert!(
                clipped.is_empty(),
                "preset `{id}` has clipped nodes: {clipped:?}"
            );
            let diags = out["diagnostics"].as_array().unwrap();
            assert!(
                diags.is_empty(),
                "preset `{id}` emitted 3D/render diagnostics: {diags:?}"
            );
        }
    }
}
