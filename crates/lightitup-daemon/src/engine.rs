use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::Local;
use lightitup_protocol::{
    BackdropMode, ClickThroughMode, DaemonStatusReport, LayoutTreeReport, Rect, RpcRequest,
    RpcResponse, RuntimeKind, SensorMockParams, SourceSpec, SourceStatus, TopicEnvelope,
    WidgetInspectParams, WidgetInspectReport, WidgetManifest, WidgetMoveParams,
    WidgetRollbackParams, WidgetSummary, WidgetUpsertParams, WindowLayer,
};
use lightitup_render::{ComputedLayout, DWriteTextMeasurer, compute_layout};
use lightitup_runtime::{
    JsRenderConfig, render_declarative_widget, render_pretranspiled_js_widget,
    render_process_widget, run_script_transformer, transpile_tsx,
};
use lightitup_sources::{
    BuiltinCollector, SecretVault, TopicBus, evaluate_source_spec_with_vault, execute_action,
    is_builtin_topic, resolve_source_path, source_topic_name,
};
use lightitup_win::{
    MenuAction, WindowEvent, is_fullscreen_active, list_monitors, resolve_widget_rect,
};
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use serde_json::{Value, json};
use tokio::sync::{Mutex, mpsc, oneshot, watch};
use tracing::{info, warn};
use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::Threading::{CreateMutexW, GetCurrentProcess};
use windows::core::PCWSTR;

use crate::DaemonError;
use crate::ipc::serve_named_pipe;
use crate::state::{
    DEFAULT_PIPE_NAME, DaemonPersistedState, MAX_REVISIONS_PER_WIDGET, PersistedWidget,
    WidgetRevision, default_data_dir,
};
use crate::ui_thread::{UiCommand, UiThreadHandle};

#[derive(Debug, Clone)]
pub struct DaemonConfig {
    pub pipe_name: String,
    pub data_dir: PathBuf,
    pub enable_tray: bool,
    pub restore_state: bool,
    pub enforce_single_instance: bool,
}

impl Default for DaemonConfig {
    fn default() -> Self {
        Self {
            pipe_name: DEFAULT_PIPE_NAME.to_string(),
            data_dir: default_data_dir(),
            enable_tray: true,
            restore_state: true,
            enforce_single_instance: true,
        }
    }
}

struct InstanceMutex(isize);

impl Drop for InstanceMutex {
    fn drop(&mut self) {
        if self.0 != 0 {
            // SAFETY: Valid kernel mutex handle owned exclusively by this daemon; `CloseHandle` is thread-safe.
            unsafe {
                let _ = CloseHandle(HANDLE(self.0 as *mut _));
            }
        }
    }
}

fn acquire_instance_mutex(pipe_name: &str) -> Result<InstanceMutex, DaemonError> {
    let sanitized: String = pipe_name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let name = format!("Local\\LightItUpDaemon_{sanitized}");
    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: Standard named mutex creation for single-instance enforcement.
    unsafe {
        let handle = CreateMutexW(None, false, PCWSTR(wide.as_ptr()))
            .map_err(|e| DaemonError::Runtime(format!("CreateMutexW failed: {e}")))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = CloseHandle(handle);
            return Err(DaemonError::AlreadyRunning(pipe_name.to_string()));
        }
        Ok(InstanceMutex(handle.0 as isize))
    }
}

struct LoadedWidget {
    id: String,
    dir: PathBuf,
    manifest: WidgetManifest,
    entry_source: String,
    transpiled_js: Option<String>,
    last_render_fingerprint: u64,
    bounds: Rect,
    layer: WindowLayer,
    click_through: ClickThroughMode,
    backdrop: BackdropMode,
    visible: bool,
    last_layout: Option<ComputedLayout>,
    last_tree: Option<LayoutTreeReport>,
    last_error: Option<String>,
    console_logs: Vec<String>,
    warnings: Vec<String>,
    js_eval_ms: f64,
    render_ms: f64,
    js_memory_bytes: usize,
    revision: u64,
    revisions: VecDeque<WidgetRevision>,
    last_http_poll: HashMap<String, Instant>,
}

impl LoadedWidget {
    fn summary(&self) -> WidgetSummary {
        WidgetSummary {
            id: self.id.clone(),
            name: self.manifest.name.clone(),
            dir: self.dir.to_string_lossy().into_owned(),
            bounds: self.bounds.clone(),
            layer: self.layer,
            click_through: self.click_through,
            backdrop: self.backdrop,
            revision: self.revision,
            revisions_count: self.revisions.len(),
            status: if self.last_error.is_some() {
                "degraded".into()
            } else {
                "running".into()
            },
            last_error: self.last_error.clone(),
            js_eval_ms: self.js_eval_ms,
            render_ms: self.render_ms,
            js_memory_bytes: self.js_memory_bytes,
        }
    }

    fn subscribed_topics(&self) -> Vec<String> {
        let mut topics = Vec::new();
        for src in &self.manifest.sources {
            topics.push(source_topic_name(src).to_string());
        }
        for p in &self.manifest.permissions.sources {
            if !topics.contains(p) {
                topics.push(p.clone());
            }
        }
        topics
    }
}

struct EngineCore {
    config: DaemonConfig,
    started_at: Instant,
    edit_mode: bool,
    fullscreen_paused: bool,
    theme: serde_json::Map<String, Value>,
    bus: TopicBus,
    collector: BuiltinCollector,
    vault: SecretVault,
    layout_measurer: DWriteTextMeasurer,
    ui: UiThreadHandle,
    widgets: BTreeMap<String, LoadedWidget>,
    watcher: Option<RecommendedWatcher>,
    watched_paths: Vec<PathBuf>,
    shutdown_tx: watch::Sender<bool>,
}

impl EngineCore {
    fn watch_path(&mut self, path: &Path) {
        let canon = path.to_path_buf();
        if self.watched_paths.contains(&canon) {
            return;
        }
        if let Some(watcher) = self.watcher.as_mut() {
            let mode = if canon.is_dir() {
                RecursiveMode::Recursive
            } else {
                RecursiveMode::NonRecursive
            };
            if watcher.watch(&canon, mode).is_ok() {
                self.watched_paths.push(canon);
            }
        }
    }

    fn cleanup_unused_watchers(&mut self) {
        let mut needed: Vec<PathBuf> = Vec::new();
        for w in self.widgets.values() {
            needed.push(w.dir.clone());
            for src in &w.manifest.sources {
                if let SourceSpec::Fs { path, .. } = src {
                    let resolved = resolve_source_path(path, Some(&w.dir));
                    if let Some(parent) = resolved.parent() {
                        needed.push(parent.to_path_buf());
                    }
                }
            }
        }
        let stale: Vec<PathBuf> = self
            .watched_paths
            .iter()
            .filter(|p| !needed.contains(*p))
            .cloned()
            .collect();
        if let Some(watcher) = self.watcher.as_mut() {
            for p in &stale {
                let _ = watcher.unwatch(p);
            }
        }
        self.watched_paths.retain(|p| !stale.contains(p));
    }

    fn compute_fingerprint(
        &self,
        manifest: &WidgetManifest,
        entry_source: &str,
        subscribed_topics: &[String],
    ) -> u64 {
        let mut hasher = DefaultHasher::new();
        entry_source.hash(&mut hasher);
        if let Ok(w) = serde_json::to_string(&manifest.window) {
            w.hash(&mut hasher);
        }
        Value::Object(self.theme.clone()).to_string().hash(&mut hasher);
        for topic in subscribed_topics {
            topic.hash(&mut hasher);
            if let Some(val) = self.bus.get_data(topic) {
                val.to_string().hash(&mut hasher);
            }
        }
        hasher.finish()
    }

    fn save_state(&self) {
        let persisted = DaemonPersistedState {
            version: 1,
            theme: self.theme.clone(),
            widgets: self
                .widgets
                .values()
                .map(|w| PersistedWidget {
                    id: w.id.clone(),
                    dir: w.dir.to_string_lossy().into_owned(),
                    x: w.bounds.x,
                    y: w.bounds.y,
                    layer: w.layer,
                    click_through: w.click_through,
                    backdrop: w.backdrop,
                })
                .collect(),
        };
        if let Err(err) = persisted.save(&self.config.data_dir) {
            warn!("failed to persist state.json: {err}");
        }
    }

    fn status_report(&self) -> DaemonStatusReport {
        DaemonStatusReport {
            running: true,
            pid: std::process::id(),
            pipe_name: self.config.pipe_name.clone(),
            uptime_ms: self.started_at.elapsed().as_millis() as u64,
            active_widgets: self.widgets.len(),
            edit_mode: self.edit_mode,
            fullscreen_paused: self.fullscreen_paused,
            memory_working_set_bytes: current_working_set_bytes(),
            data_dir: self.config.data_dir.to_string_lossy().into_owned(),
        }
    }

    fn refresh_sources_for_manifest(&mut self, manifest: &WidgetManifest, dir: &Path) {
        for src in &manifest.sources {
            match src {
                SourceSpec::Script { .. } => {}
                _ => {
                    let env = evaluate_source_spec_with_vault(
                        src,
                        &mut self.collector,
                        Some(dir),
                        Some(&self.vault),
                    );
                    self.bus.publish(env);
                }
            }
        }
        for perm in &manifest.permissions.sources {
            if self.bus.get_data(perm).is_none() && is_builtin_topic(perm) {
                let env = self.collector.read(perm);
                self.bus.publish(env);
            }
        }
        // Evaluate derived `script` transformers after upstream sources are populated.
        self.evaluate_script_sources(manifest, dir);
    }

    fn evaluate_script_sources(&mut self, manifest: &WidgetManifest, dir: &Path) {
        let mut scripts: Vec<(String, String, Vec<String>)> = Vec::new();
        for src in &manifest.sources {
            if let SourceSpec::Script { id, entry, inputs } = src {
                scripts.push((id.clone(), entry.clone(), inputs.clone()));
            }
        }
        if scripts.is_empty() {
            return;
        }
        let snapshot = self.bus.snapshot_data_map();
        for (sid, entry, inputs) in scripts {
            let start = Instant::now();
            let now_ms = Local::now().timestamp_millis();
            let mut sub_inputs = BTreeMap::new();
            if inputs.is_empty() {
                for (k, v) in &snapshot {
                    sub_inputs.insert(k.clone(), v.clone());
                }
            } else {
                for inp in &inputs {
                    if let Some(v) = snapshot.get(inp) {
                        sub_inputs.insert(inp.clone(), v.clone());
                    }
                }
            }
            let path = resolve_source_path(&entry, Some(dir));
            let env = match fs::read_to_string(&path) {
                Ok(code) => match run_script_transformer(&code, &entry, &sub_inputs, 100) {
                    Ok(data) => TopicEnvelope {
                        topic: sid,
                        status: SourceStatus::Ok,
                        updated_at_ms: now_ms,
                        latency_ms: start.elapsed().as_millis() as u64,
                        data,
                        error: None,
                    },
                    Err(err) => TopicEnvelope {
                        topic: sid,
                        status: SourceStatus::Error,
                        updated_at_ms: now_ms,
                        latency_ms: start.elapsed().as_millis() as u64,
                        data: Value::Null,
                        error: Some(err.to_string()),
                    },
                },
                Err(err) => TopicEnvelope {
                    topic: sid,
                    status: SourceStatus::Error,
                    updated_at_ms: now_ms,
                    latency_ms: 0,
                    data: Value::Null,
                    error: Some(format!("failed to read `{}`: {err}", path.display())),
                },
            };
            self.bus.publish(env);
        }
    }

    fn prepare_transpiled(
        manifest: &WidgetManifest,
        entry_source: &str,
    ) -> Result<Option<String>, String> {
        match manifest.runtime {
            RuntimeKind::Js => transpile_tsx(entry_source, &manifest.entry)
                .map(Some)
                .map_err(|e| e.to_string()),
            RuntimeKind::Declarative | RuntimeKind::Process => Ok(None),
            RuntimeKind::Webview => Err("runtime = \"webview\" arrives in Phase 3 opt-in".into()),
        }
    }

    fn eval_and_layout(
        &self,
        manifest: &WidgetManifest,
        dir: &Path,
        entry_source: &str,
        transpiled_js: Option<&str>,
        bounds: Rect,
    ) -> Result<(ComputedLayout, f64, f64, usize, Vec<String>, Vec<String>), String> {
        let data_map = self.bus.snapshot_data_map();
        let theme_val = Value::Object(self.theme.clone());
        let eval_start = Instant::now();

        let (tree, eval_ms, js_memory_bytes, console_logs) = match manifest.runtime {
            RuntimeKind::Js => {
                let compiled = match transpiled_js {
                    Some(c) => std::borrow::Cow::Borrowed(c),
                    None => std::borrow::Cow::Owned(
                        transpile_tsx(entry_source, &manifest.entry).map_err(|e| e.to_string())?,
                    ),
                };
                let js_out = render_pretranspiled_js_widget(
                    &compiled,
                    &data_map,
                    &theme_val,
                    &json!({}),
                    &JsRenderConfig {
                        entry_name: manifest.entry.clone(),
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
                let tree = render_declarative_widget(
                    entry_source,
                    &manifest.entry,
                    &data_map,
                    &theme_val,
                    &json!({}),
                )
                .map_err(|e| e.to_string())?;
                (
                    tree,
                    eval_start.elapsed().as_secs_f64() * 1000.0,
                    0,
                    Vec::new(),
                )
            }
            RuntimeKind::Process => {
                let entry_path = dir.join(&manifest.entry);
                let tree = render_process_widget(
                    &manifest.id,
                    &entry_path,
                    Some(dir),
                    &data_map,
                    &json!({}),
                    bounds,
                    3000,
                )
                .map_err(|e| e.to_string())?;
                (
                    tree,
                    eval_start.elapsed().as_secs_f64() * 1000.0,
                    0,
                    Vec::new(),
                )
            }
            RuntimeKind::Webview => {
                return Err("runtime = \"webview\" is not active in this build".into());
            }
        };

        let render_start = Instant::now();
        let layout = compute_layout(
            &tree,
            manifest.window.width,
            manifest.window.height,
            &self.layout_measurer,
        )
        .map_err(|e| e.to_string())?;
        let render_ms = render_start.elapsed().as_secs_f64() * 1000.0;

        let warnings = layout.report.warnings.clone();
        Ok((
            layout,
            eval_ms,
            render_ms,
            js_memory_bytes,
            console_logs,
            warnings,
        ))
    }

    async fn upsert_widget(
        &mut self,
        dir_str: &str,
        override_pos: Option<(i32, i32)>,
    ) -> Result<WidgetSummary, String> {
        let raw_dir = PathBuf::from(dir_str);
        let dir = fs::canonicalize(&raw_dir).unwrap_or(raw_dir);
        let manifest_path = dir.join("widget.toml");
        let manifest_toml = fs::read_to_string(&manifest_path)
            .map_err(|e| format!("failed to read `{}`: {e}", manifest_path.display()))?;
        let manifest = WidgetManifest::from_toml_str(&manifest_toml).map_err(|e| e.to_string())?;
        let entry_path = dir.join(&manifest.entry);
        let entry_source = fs::read_to_string(&entry_path)
            .map_err(|e| format!("failed to read `{}`: {e}", entry_path.display()))?;
        let transpiled_js = Self::prepare_transpiled(&manifest, &entry_source)?;

        self.refresh_sources_for_manifest(&manifest, &dir);
        let initial_bounds = Rect {
            x: 0,
            y: 0,
            width: manifest.window.width.ceil().max(1.0) as i32,
            height: manifest.window.height.ceil().max(1.0) as i32,
        };
        let (layout, js_eval_ms, render_ms, js_memory_bytes, console_logs, warnings) = self
            .eval_and_layout(
                &manifest,
                &dir,
                &entry_source,
                transpiled_js.as_deref(),
                initial_bounds,
            )?;

        let monitors = list_monitors().unwrap_or_default();
        let w = layout.width.ceil().max(1.0) as i32;
        let h = layout.height.ceil().max(1.0) as i32;
        let mut rect = resolve_widget_rect(&manifest.window, w, h, &monitors);
        if let Some((x, y)) = override_pos {
            rect.x = x;
            rect.y = y;
        } else if let Some(prev) = self.widgets.get(&manifest.id) {
            rect.x = prev.bounds.x;
            rect.y = prev.bounds.y;
        }

        let layer = manifest.window.layer;
        let click_through = manifest.window.click_through;
        let backdrop = manifest.window.backdrop;

        let (reply_tx, reply_rx) = oneshot::channel();
        self.ui
            .send(UiCommand::UpsertSurface {
                id: manifest.id.clone(),
                rect: rect.clone(),
                layer,
                click_through,
                backdrop,
                layout: layout.clone(),
                reply: reply_tx,
            })
            .map_err(|e| e.to_string())?;

        let actual_bounds = reply_rx
            .await
            .map_err(|_| "UI thread dropped upsert reply".to_string())??;

        // Watch widget directory and any external `fs` source paths for instant HMR.
        self.watch_path(&dir);
        for src in &manifest.sources {
            if let SourceSpec::Fs { path, .. } = src {
                let resolved = resolve_source_path(path, Some(&dir));
                if let Some(parent) = resolved.parent() {
                    self.watch_path(parent);
                }
            }
        }

        let id = manifest.id.clone();
        let (next_rev, mut revisions) = match self.widgets.remove(&id) {
            Some(old) => (old.revision + 1, old.revisions),
            None => (1, VecDeque::new()),
        };

        revisions.push_back(WidgetRevision {
            revision: next_rev,
            saved_at_ms: Local::now().timestamp_millis(),
            manifest_toml,
            entry_source: entry_source.clone(),
            x: actual_bounds.x,
            y: actual_bounds.y,
            layer,
            click_through,
            backdrop,
        });
        while revisions.len() > MAX_REVISIONS_PER_WIDGET {
            revisions.pop_front();
        }

        let mut loaded = LoadedWidget {
            id: id.clone(),
            dir,
            manifest,
            entry_source,
            transpiled_js,
            last_render_fingerprint: 0,
            bounds: actual_bounds,
            layer,
            click_through,
            backdrop,
            visible: true,
            last_tree: Some(layout.report.clone()),
            last_layout: Some(layout),
            last_error: None,
            console_logs,
            warnings,
            js_eval_ms,
            render_ms,
            js_memory_bytes,
            revision: next_rev,
            revisions,
            last_http_poll: HashMap::new(),
        };
        let topics = loaded.subscribed_topics();
        loaded.last_render_fingerprint =
            self.compute_fingerprint(&loaded.manifest, &loaded.entry_source, &topics);
        let summary = loaded.summary();
        self.widgets.insert(id, loaded);
        self.save_state();
        Ok(summary)
    }

    async fn reload_widget(&mut self, id: &str) -> Result<WidgetSummary, String> {
        let Some(existing) = self.widgets.get(id) else {
            return Err(format!("widget `{id}` is not loaded"));
        };
        let dir = existing.dir.clone();
        let manifest_path = dir.join("widget.toml");
        let manifest_toml = match fs::read_to_string(&manifest_path) {
            Ok(s) => s,
            Err(err) => {
                if let Some(w) = self.widgets.get_mut(id) {
                    w.last_error = Some(format!("HMR manifest read error: {err}"));
                }
                return Err(format!("failed to read manifest: {err}"));
            }
        };
        let manifest = match WidgetManifest::from_toml_str(&manifest_toml) {
            Ok(m) => m,
            Err(err) => {
                if let Some(w) = self.widgets.get_mut(id) {
                    w.last_error = Some(format!("HMR manifest parse error: {err}"));
                }
                return Err(err.to_string());
            }
        };
        let entry_path = dir.join(&manifest.entry);
        let entry_source = match fs::read_to_string(&entry_path) {
            Ok(s) => s,
            Err(err) => {
                if let Some(w) = self.widgets.get_mut(id) {
                    w.last_error = Some(format!("HMR entry read error: {err}"));
                }
                return Err(format!("failed to read entry: {err}"));
            }
        };

        self.refresh_sources_for_manifest(&manifest, &dir);

        // Last-known-good HMR preservation: if compile/eval fails, keep the previous rendered frame!
        let transpiled_js = match Self::prepare_transpiled(&manifest, &entry_source) {
            Ok(t) => t,
            Err(err) => {
                if let Some(w) = self.widgets.get_mut(id) {
                    w.last_error = Some(err.clone());
                }
                return Err(err);
            }
        };
        let bounds_now = self.widgets[id].bounds.clone();
        let eval_res = self.eval_and_layout(
            &manifest,
            &dir,
            &entry_source,
            transpiled_js.as_deref(),
            bounds_now,
        );
        let (layout, js_eval_ms, render_ms, js_memory_bytes, console_logs, warnings) =
            match eval_res {
                Ok(v) => v,
                Err(err) => {
                    if let Some(w) = self.widgets.get_mut(id) {
                        w.last_error = Some(err.clone());
                    }
                    return Err(err);
                }
            };

        let backdrop = manifest.window.backdrop;
        let dynamic_size = manifest.window.dynamic_size;
        let _ = self.ui.send(UiCommand::PresentLayout {
            id: id.to_string(),
            layout: layout.clone(),
            backdrop,
            dynamic_size,
        });

        let topics = {
            let mut t = Vec::new();
            for src in &manifest.sources {
                t.push(source_topic_name(src).to_string());
            }
            for p in &manifest.permissions.sources {
                if !t.contains(p) {
                    t.push(p.clone());
                }
            }
            t
        };
        let fp = self.compute_fingerprint(&manifest, &entry_source, &topics);

        let w = self.widgets.get_mut(id).unwrap();
        w.revision += 1;
        w.manifest = manifest;
        w.entry_source = entry_source.clone();
        w.transpiled_js = transpiled_js;
        w.last_render_fingerprint = fp;
        w.backdrop = backdrop;
        w.bounds.width = layout.width.ceil().max(1.0) as i32;
        w.bounds.height = layout.height.ceil().max(1.0) as i32;
        w.last_tree = Some(layout.report.clone());
        w.last_layout = Some(layout);
        w.last_error = None;
        w.console_logs = console_logs;
        w.warnings = warnings;
        w.js_eval_ms = js_eval_ms;
        w.render_ms = render_ms;
        w.js_memory_bytes = js_memory_bytes;
        w.revisions.push_back(WidgetRevision {
            revision: w.revision,
            saved_at_ms: Local::now().timestamp_millis(),
            manifest_toml,
            entry_source,
            x: w.bounds.x,
            y: w.bounds.y,
            layer: w.layer,
            click_through: w.click_through,
            backdrop: w.backdrop,
        });
        while w.revisions.len() > MAX_REVISIONS_PER_WIDGET {
            w.revisions.pop_front();
        }
        let summary = w.summary();
        self.save_state();
        Ok(summary)
    }

    async fn move_widget(&mut self, params: WidgetMoveParams) -> Result<WidgetSummary, String> {
        let Some(existing) = self.widgets.get(&params.id) else {
            return Err(format!("widget `{}` is not loaded", params.id));
        };

        let mut target_rect = existing.bounds.clone();
        if params.monitor.is_some() || params.anchor.is_some() {
            let mut win_cfg = existing.manifest.window.clone();
            if let Some(m) = params.monitor {
                win_cfg.monitor = m;
            }
            if let Some(a) = params.anchor {
                win_cfg.anchor = a;
            }
            let monitors = list_monitors().unwrap_or_default();
            target_rect = resolve_widget_rect(
                &win_cfg,
                existing.bounds.width,
                existing.bounds.height,
                &monitors,
            );
        }
        if let Some(x) = params.x {
            target_rect.x = x;
        }
        if let Some(y) = params.y {
            target_rect.y = y;
        }

        let (reply_tx, reply_rx) = oneshot::channel();
        self.ui
            .send(UiCommand::UpdateWindow {
                id: params.id.clone(),
                rect: Some(target_rect),
                layer: params.layer,
                click_through: params.click_through,
                backdrop: params.backdrop,
                reply: reply_tx,
            })
            .map_err(|e| e.to_string())?;

        let actual_bounds = reply_rx
            .await
            .map_err(|_| "UI thread dropped move reply".to_string())??;

        let w = self.widgets.get_mut(&params.id).unwrap();
        w.bounds = actual_bounds;
        if let Some(ly) = params.layer {
            w.layer = ly;
        }
        if let Some(ct) = params.click_through {
            w.click_through = ct;
        }
        if let Some(bd) = params.backdrop {
            w.backdrop = bd;
        }
        let summary = w.summary();
        self.save_state();
        Ok(summary)
    }

    async fn rollback_widget(
        &mut self,
        params: WidgetRollbackParams,
    ) -> Result<WidgetSummary, String> {
        let Some(existing) = self.widgets.get(&params.id) else {
            return Err(format!("widget `{}` is not loaded", params.id));
        };
        let target = if let Some(rev) = params.revision {
            existing
                .revisions
                .iter()
                .find(|r| r.revision == rev)
                .cloned()
                .ok_or_else(|| format!("revision {rev} not found for `{}`", params.id))?
        } else if existing.revisions.len() >= 2 {
            existing.revisions[existing.revisions.len() - 2].clone()
        } else {
            return Err(format!(
                "widget `{}` has no previous revision to roll back to",
                params.id
            ));
        };

        let manifest =
            WidgetManifest::from_toml_str(&target.manifest_toml).map_err(|e| e.to_string())?;
        let transpiled_js = Self::prepare_transpiled(&manifest, &target.entry_source)?;
        let dir = existing.dir.clone();
        let rb_bounds = Rect {
            x: target.x,
            y: target.y,
            width: manifest.window.width.ceil().max(1.0) as i32,
            height: manifest.window.height.ceil().max(1.0) as i32,
        };
        let (layout, js_eval_ms, render_ms, js_memory_bytes, console_logs, warnings) = self
            .eval_and_layout(
                &manifest,
                &dir,
                &target.entry_source,
                transpiled_js.as_deref(),
                rb_bounds,
            )?;

        let rect = Rect {
            x: target.x,
            y: target.y,
            width: layout.width.ceil().max(1.0) as i32,
            height: layout.height.ceil().max(1.0) as i32,
        };
        let (reply_tx, reply_rx) = oneshot::channel();
        self.ui
            .send(UiCommand::UpsertSurface {
                id: params.id.clone(),
                rect,
                layer: target.layer,
                click_through: target.click_through,
                backdrop: target.backdrop,
                layout: layout.clone(),
                reply: reply_tx,
            })
            .map_err(|e| e.to_string())?;

        let actual_bounds = reply_rx
            .await
            .map_err(|_| "UI thread dropped rollback reply".to_string())??;

        let topics: Vec<String> = manifest
            .sources
            .iter()
            .map(|s| source_topic_name(s).to_string())
            .collect();
        let fp = self.compute_fingerprint(&manifest, &target.entry_source, &topics);

        let w = self.widgets.get_mut(&params.id).unwrap();
        w.manifest = manifest;
        w.entry_source = target.entry_source;
        w.transpiled_js = transpiled_js;
        w.last_render_fingerprint = fp;
        w.bounds = actual_bounds;
        w.layer = target.layer;
        w.click_through = target.click_through;
        w.backdrop = target.backdrop;
        w.revision = target.revision;
        w.last_tree = Some(layout.report.clone());
        w.last_layout = Some(layout);
        w.last_error = None;
        w.console_logs = console_logs;
        w.warnings = warnings;
        w.js_eval_ms = js_eval_ms;
        w.render_ms = render_ms;
        w.js_memory_bytes = js_memory_bytes;
        let summary = w.summary();
        self.save_state();
        Ok(summary)
    }

    async fn inspect_widget(
        &self,
        params: WidgetInspectParams,
    ) -> Result<WidgetInspectReport, String> {
        let Some(w) = self.widgets.get(&params.id) else {
            return Err(format!("widget `{}` is not loaded", params.id));
        };

        let mut saved_path = None;
        if let Some(path_str) = params.screenshot_path {
            let Some(layout) = w.last_layout.clone() else {
                return Err(format!("widget `{}` has no rendered layout yet", params.id));
            };
            let (reply_tx, reply_rx) = oneshot::channel();
            self.ui
                .send(UiCommand::RenderPng {
                    layout,
                    reply: reply_tx,
                })
                .map_err(|e| e.to_string())?;
            let png_bytes = reply_rx
                .await
                .map_err(|_| "UI thread dropped screenshot reply".to_string())??;

            let out_path = PathBuf::from(&path_str);
            if let Some(parent) = out_path.parent()
                && !parent.as_os_str().is_empty()
            {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            fs::write(&out_path, &png_bytes).map_err(|e| e.to_string())?;
            saved_path = Some(out_path.to_string_lossy().into_owned());
        }

        Ok(WidgetInspectReport {
            summary: w.summary(),
            tree: w.last_tree.clone(),
            console_logs: w.console_logs.clone(),
            warnings: w.warnings.clone(),
            screenshot_path: saved_path,
        })
    }

    fn remove_widget(&mut self, id: &str) -> bool {
        let removed = self.widgets.remove(id).is_some();
        if removed {
            let _ = self.ui.send(UiCommand::RemoveWidget { id: id.to_string() });
            self.cleanup_unused_watchers();
            self.save_state();
        }
        removed
    }

    fn tick_sources_and_present(&mut self) {
        let fullscreen = is_fullscreen_active();
        self.fullscreen_paused = fullscreen;

        // Always prune expired TTL `data.push` payloads so unused push topics never grow RAM.
        let _expired = self.bus.prune_expired();

        if self.widgets.is_empty() {
            return;
        }

        // Deduplicated builtin topics subscribed by active non-paused widgets.
        let mut needed_builtins = Vec::<String>::new();
        for w in self.widgets.values() {
            if fullscreen && w.manifest.window.pause_on_fullscreen {
                continue;
            }
            for topic in w.subscribed_topics() {
                if is_builtin_topic(&topic) && !needed_builtins.contains(&topic) {
                    needed_builtins.push(topic);
                }
            }
        }
        for topic in &needed_builtins {
            let env = self.collector.read(topic);
            self.bus.publish(env);
        }

        // Poll due `http` and `shm` sources for active non-paused widgets.
        let now = Instant::now();
        let ids: Vec<String> = self.widgets.keys().cloned().collect();
        for id in ids {
            let (paused, dir, polled_specs) = {
                let w = &self.widgets[&id];
                let paused = fullscreen && w.manifest.window.pause_on_fullscreen;
                let specs: Vec<(String, SourceSpec, u64)> = w
                    .manifest
                    .sources
                    .iter()
                    .filter_map(|s| match s {
                        SourceSpec::Http {
                            id: sid,
                            interval_ms,
                            ..
                        } => Some((sid.clone(), s.clone(), (*interval_ms).max(500))),
                        SourceSpec::Shm {
                            id: sid,
                            interval_ms,
                            ..
                        } => Some((sid.clone(), s.clone(), (*interval_ms).max(100))),
                        SourceSpec::Command {
                            id: sid,
                            interval_ms,
                            ..
                        } => Some((sid.clone(), s.clone(), (*interval_ms).max(1000))),
                        _ => None,
                    })
                    .collect();
                (paused, w.dir.clone(), specs)
            };
            if paused {
                continue;
            }

            for (sid, spec, interval_ms) in polled_specs {
                let due = self.widgets[&id]
                    .last_http_poll
                    .get(&sid)
                    .map(|t| now.duration_since(*t) >= Duration::from_millis(interval_ms))
                    .unwrap_or(true);
                if due {
                    let env = evaluate_source_spec_with_vault(
                        &spec,
                        &mut self.collector,
                        Some(&dir),
                        Some(&self.vault),
                    );
                    self.bus.publish(env);
                    if let Some(w) = self.widgets.get_mut(&id) {
                        w.last_http_poll.insert(sid, now);
                    }
                }
            }

            let manifest_clone = self.widgets[&id].manifest.clone();
            self.evaluate_script_sources(&manifest_clone, &dir);

            // Skip JS eval, Taffy layout, and GPU present when subscribed inputs are identical.
            let should_render = if let Some(w) = self.widgets.get(&id) {
                let topics = w.subscribed_topics();
                let fp = self.compute_fingerprint(&w.manifest, &w.entry_source, &topics);
                fp != w.last_render_fingerprint || w.last_error.is_some()
            } else {
                false
            };
            if should_render {
                self.rerender_live_widget(&id);
            }
        }
    }

    fn rerender_live_widget(&mut self, id: &str) {
        let Some((manifest, dir, entry_source, transpiled_js, bounds, backdrop, dynamic_size, topics)) =
            self.widgets.get(id).map(|w| {
                (
                    w.manifest.clone(),
                    w.dir.clone(),
                    w.entry_source.clone(),
                    w.transpiled_js.clone(),
                    w.bounds.clone(),
                    w.backdrop,
                    w.manifest.window.dynamic_size,
                    w.subscribed_topics(),
                )
            })
        else {
            return;
        };

        let fp = self.compute_fingerprint(&manifest, &entry_source, &topics);

        match self.eval_and_layout(
            &manifest,
            &dir,
            &entry_source,
            transpiled_js.as_deref(),
            bounds,
        ) {
            Ok((layout, js_eval_ms, render_ms, js_memory_bytes, console_logs, warnings)) => {
                let _ = self.ui.send(UiCommand::PresentLayout {
                    id: id.to_string(),
                    layout: layout.clone(),
                    backdrop,
                    dynamic_size,
                });
                if let Some(w) = self.widgets.get_mut(id) {
                    w.last_render_fingerprint = fp;
                    w.last_tree = Some(layout.report.clone());
                    w.last_layout = Some(layout);
                    w.last_error = None;
                    w.js_eval_ms = js_eval_ms;
                    w.render_ms = render_ms;
                    w.js_memory_bytes = js_memory_bytes;
                    w.console_logs = console_logs;
                    w.warnings = warnings;
                }
            }
            Err(err) => {
                if let Some(w) = self.widgets.get_mut(id) {
                    w.last_error = Some(err);
                }
            }
        }
    }

    async fn handle_fs_change(&mut self, paths: Vec<PathBuf>) {
        let mut to_reload_bundle = Vec::new();
        let mut to_rerender_fs = Vec::new();

        for (id, w) in &self.widgets {
            let mut bundle_hit = false;
            for p in &paths {
                if p.starts_with(&w.dir) {
                    bundle_hit = true;
                    break;
                }
            }
            if bundle_hit {
                to_reload_bundle.push(id.clone());
                continue;
            }

            for src in &w.manifest.sources {
                if let SourceSpec::Fs { path, .. } = src {
                    let resolved = resolve_source_path(path, Some(&w.dir));
                    if paths.iter().any(|p| p == &resolved || resolved.ends_with(p)) {
                        to_rerender_fs.push((id.clone(), src.clone(), w.dir.clone()));
                    }
                }
            }
        }

        for id in to_reload_bundle {
            info!("HMR reloading widget `{id}` after file change");
            if let Err(err) = self.reload_widget(&id).await {
                warn!("HMR reload failed for `{id}` (keeping last-known-good frame): {err}");
            }
        }

        for (id, spec, dir) in to_rerender_fs {
            let env = evaluate_source_spec_with_vault(
                &spec,
                &mut self.collector,
                Some(&dir),
                Some(&self.vault),
            );
            self.bus.publish(env);
            self.rerender_live_widget(&id);
        }
    }

    fn invoke_widget_action(
        &mut self,
        widget_id: &str,
        action_id: &str,
        args: &Value,
    ) -> Result<Value, String> {
        let Some(w) = self.widgets.get(widget_id) else {
            return Err(format!("widget `{widget_id}` is not loaded"));
        };
        let manifest = w.manifest.clone();
        let dir = w.dir.clone();

        let spec = manifest
            .actions
            .iter()
            .find(|a| a.id == action_id)
            .cloned()
            .ok_or_else(|| format!("action `{action_id}` not declared on widget `{widget_id}`"))?;

        if !manifest.permissions.actions.is_empty()
            && !manifest.permissions.actions.iter().any(|a| a == action_id)
        {
            return Err(format!(
                "action `{action_id}` not permitted by [permissions].actions on `{widget_id}`"
            ));
        }

        let result = execute_action(&spec, args, Some(&dir), Some(&self.vault))?;
        self.refresh_sources_for_manifest(&manifest, &dir);
        self.rerender_live_widget(widget_id);
        Ok(result)
    }

    fn group_list(&self) -> BTreeMap<String, Vec<String>> {
        let mut map: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for w in self.widgets.values() {
            for g in &w.manifest.groups {
                map.entry(g.clone()).or_default().push(w.id.clone());
            }
        }
        map
    }

    fn set_group_visible(&mut self, group: &str, visible: bool) -> Vec<String> {
        let ids: Vec<String> = self
            .widgets
            .values()
            .filter(|w| w.manifest.groups.iter().any(|g| g == group))
            .map(|w| w.id.clone())
            .collect();
        for wid in &ids {
            if let Some(w) = self.widgets.get_mut(wid) {
                w.visible = visible;
            }
            let _ = self.ui.send(UiCommand::SetVisible {
                id: wid.clone(),
                visible,
            });
        }
        ids
    }

    fn toggle_group(&mut self, group: &str) -> (bool, Vec<String>) {
        let any_visible = self
            .widgets
            .values()
            .filter(|w| w.manifest.groups.iter().any(|g| g == group))
            .any(|w| w.visible);
        let next = !any_visible;
        let ids = self.set_group_visible(group, next);
        (next, ids)
    }
}

fn find_handler_spec(layout: &ComputedLayout, node_key: Option<&str>, is_wheel: bool) -> Option<String> {
    let key = node_key?;
    for n in &layout.nodes {
        if n.node.key.as_deref() == Some(key) {
            return if is_wheel {
                n.node.handlers.on_wheel.clone()
            } else {
                n.node.handlers.on_click.clone()
            };
        }
    }
    None
}

/// Parses `"action:toggle_todo?line=2"` (or plain `"toggle_todo"`) into `(action_id, json_args)`.
fn parse_action_uri(spec: &str) -> Option<(String, Value)> {
    let raw = spec.strip_prefix("action:").unwrap_or(spec).trim();
    if raw.is_empty() || raw.starts_with("cb:") {
        return None;
    }
    let (id, query) = match raw.split_once('?') {
        Some((a, q)) => (a.trim(), Some(q)),
        None => (raw, None),
    };
    let mut map = serde_json::Map::new();
    if let Some(q) = query {
        for pair in q.split('&') {
            if pair.is_empty() {
                continue;
            }
            if let Some((k, v)) = pair.split_once('=') {
                let parsed = if let Ok(n) = v.parse::<i64>() {
                    Value::from(n)
                } else if let Ok(f) = v.parse::<f64>() {
                    Value::from(f)
                } else if v == "true" {
                    Value::Bool(true)
                } else if v == "false" {
                    Value::Bool(false)
                } else {
                    Value::String(v.to_string())
                };
                map.insert(k.to_string(), parsed);
            }
        }
    }
    Some((id.to_string(), Value::Object(map)))
}

fn current_working_set_bytes() -> u64 {
    let mut pmc = PROCESS_MEMORY_COUNTERS {
        cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        ..Default::default()
    };
    // SAFETY: Standard read-only memory counter query for the current process.
    unsafe {
        if GetProcessMemoryInfo(GetCurrentProcess(), &mut pmc, pmc.cb).is_ok() {
            pmc.WorkingSetSize as u64
        } else {
            0
        }
    }
}

/// Runs `lightitup-daemon` in the current async Tokio context until stopped via IPC, Tray, or Ctrl+C.
pub async fn run_daemon(config: DaemonConfig) -> Result<(), DaemonError> {
    let _instance_guard = if config.enforce_single_instance {
        Some(acquire_instance_mutex(&config.pipe_name)?)
    } else {
        None
    };

    let (win_event_tx, mut win_event_rx) = mpsc::unbounded_channel::<WindowEvent>();
    let ui = UiThreadHandle::spawn(config.enable_tray, win_event_tx)?;
    let layout_measurer =
        DWriteTextMeasurer::new().map_err(|e| DaemonError::Runtime(e.to_string()))?;

    let (fs_tx, mut fs_rx) = mpsc::unbounded_channel::<Vec<PathBuf>>();
    let watcher = notify::recommended_watcher(move |res: Result<Event, notify::Error>| {
        if let Ok(ev) = res
            && !ev.paths.is_empty()
        {
            let _ = fs_tx.send(ev.paths);
        }
    })
    .ok();

    let (shutdown_tx, shutdown_rx) = watch::channel(false);

    let core = Arc::new(Mutex::new(EngineCore {
        config: config.clone(),
        started_at: Instant::now(),
        edit_mode: false,
        fullscreen_paused: false,
        theme: serde_json::Map::new(),
        bus: TopicBus::new(),
        collector: BuiltinCollector::new(),
        vault: SecretVault::in_dir(&config.data_dir),
        layout_measurer,
        ui,
        widgets: BTreeMap::new(),
        watcher,
        watched_paths: Vec::new(),
        shutdown_tx: shutdown_tx.clone(),
    }));

    // Restore persisted widgets and theme tokens from `state.json` if enabled.
    if config.restore_state {
        let persisted = DaemonPersistedState::load(&config.data_dir);
        {
            let mut guard = core.lock().await;
            guard.theme = persisted.theme;
        }
        for saved in persisted.widgets {
            let mut guard = core.lock().await;
            if let Err(err) = guard
                .upsert_widget(&saved.dir, Some((saved.x, saved.y)))
                .await
            {
                warn!("failed to restore widget `{}` from `{}`: {err}", saved.id, saved.dir);
            }
        }
    }

    // Spawn telemetry & fullscreen-pause loop.
    let tick_core = Arc::clone(&core);
    let mut tick_shutdown = shutdown_rx.clone();
    let tick_task = tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(1));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                _ = tick_shutdown.changed() => {
                    if *tick_shutdown.borrow() {
                        break;
                    }
                }
                _ = interval.tick() => {
                    let mut guard = tick_core.lock().await;
                    guard.tick_sources_and_present();
                }
            }
        }
    });

    // Spawn window event & HMR file-watch dispatcher.
    let ev_core = Arc::clone(&core);
    let mut ev_shutdown = shutdown_rx.clone();
    let ev_task = tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = ev_shutdown.changed() => {
                    if *ev_shutdown.borrow() {
                        break;
                    }
                }
                Some(ev) = win_event_rx.recv() => {
                    let mut guard = ev_core.lock().await;
                    match ev {
                        WindowEvent::Moved { id, x, y } => {
                            if let Some(w) = guard.widgets.get_mut(&id) {
                                w.bounds.x = x;
                                w.bounds.y = y;
                            }
                            guard.save_state();
                        }
                        WindowEvent::Menu { id, action } => match action {
                            MenuAction::ToggleEditMode => {
                                guard.edit_mode = !guard.edit_mode;
                                let enabled = guard.edit_mode;
                                let _ = guard.ui.send(UiCommand::SetEditMode { enabled });
                            }
                            MenuAction::RefreshWidget => {
                                if let Some(wid) = id {
                                    let _ = guard.reload_widget(&wid).await;
                                }
                            }
                            MenuAction::ReloadAll => {
                                let ids: Vec<String> = guard.widgets.keys().cloned().collect();
                                for wid in ids {
                                    let _ = guard.reload_widget(&wid).await;
                                }
                            }
                            MenuAction::RemoveWidget => {
                                if let Some(wid) = id {
                                    guard.remove_widget(&wid);
                                }
                            }
                            MenuAction::ExitDaemon => {
                                let _ = guard.shutdown_tx.send(true);
                            }
                        },
                        WindowEvent::DpiChanged { id, rect, .. } => {
                            if let Some(w) = guard.widgets.get_mut(&id) {
                                w.bounds = rect;
                            }
                            guard.rerender_live_widget(&id);
                        }
                        WindowEvent::Click { id, node_key, .. } => {
                            let parsed = guard
                                .widgets
                                .get(&id)
                                .and_then(|w| w.last_layout.as_ref())
                                .and_then(|l| find_handler_spec(l, node_key.as_deref(), false))
                                .and_then(|spec| parse_action_uri(&spec));
                            if let Some((action_id, args)) = parsed {
                                if let Err(err) = guard.invoke_widget_action(&id, &action_id, &args) {
                                    warn!("click action `{action_id}` on `{id}` failed: {err}");
                                }
                            }
                        }
                        WindowEvent::Wheel { id, node_key, delta } => {
                            let parsed = guard
                                .widgets
                                .get(&id)
                                .and_then(|w| w.last_layout.as_ref())
                                .and_then(|l| find_handler_spec(l, node_key.as_deref(), true))
                                .and_then(|spec| parse_action_uri(&spec));
                            if let Some((action_id, mut args)) = parsed {
                                if let Some(obj) = args.as_object_mut() {
                                    let step = if delta >= 0 { 5 } else { -5 };
                                    obj.entry("delta").or_insert(json!(step));
                                }
                                if let Err(err) = guard.invoke_widget_action(&id, &action_id, &args) {
                                    warn!("wheel action `{action_id}` on `{id}` failed: {err}");
                                }
                            }
                        }
                    }
                }
                Some(paths) = fs_rx.recv() => {
                    // Debounce rapid editor write/rename bursts (50ms).
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    let mut batch = paths;
                    while let Ok(more) = fs_rx.try_recv() {
                        batch.extend(more);
                    }
                    let mut guard = ev_core.lock().await;
                    guard.handle_fs_change(batch).await;
                }
            }
        }
    });

    // RPC request handler closure.
    let rpc_core = Arc::clone(&core);
    let rpc_handler = Arc::new(move |req: RpcRequest| {
        let core = Arc::clone(&rpc_core);
        async move { dispatch_rpc(core, req).await }
    });

    info!("LightItUp daemon listening on `{}`", config.pipe_name);
    let pipe_res = serve_named_pipe(config.pipe_name.clone(), rpc_handler, shutdown_rx.clone()).await;

    let _ = shutdown_tx.send(true);
    let _ = tick_task.await;
    let _ = ev_task.await;

    // Flush state and shut down UI thread cleanly.
    {
        let mut guard = core.lock().await;
        guard.save_state();
        guard.ui.shutdown();
    }

    let _ = shutdown_rx.borrow();
    pipe_res
}

async fn dispatch_rpc(core: Arc<Mutex<EngineCore>>, req: RpcRequest) -> RpcResponse {
    let id = req.id;
    let res: Result<Value, String> = match req.method.as_str() {
        "daemon.status" => {
            let guard = core.lock().await;
            serde_json::to_value(guard.status_report()).map_err(|e| e.to_string())
        }
        "daemon.stop" => {
            let guard = core.lock().await;
            let _ = guard.shutdown_tx.send(true);
            Ok(json!({ "stopping": true }))
        }
        "daemon.edit_mode" => {
            let mut guard = core.lock().await;
            let enabled = req
                .params
                .get("enabled")
                .and_then(|v| v.as_bool())
                .unwrap_or(!guard.edit_mode);
            guard.edit_mode = enabled;
            let _ = guard.ui.send(UiCommand::SetEditMode { enabled });
            Ok(json!({ "editMode": enabled }))
        }
        "widget.list" => {
            let guard = core.lock().await;
            let list: Vec<WidgetSummary> = guard.widgets.values().map(|w| w.summary()).collect();
            serde_json::to_value(list).map_err(|e| e.to_string())
        }
        "widget.upsert" => match serde_json::from_value::<WidgetUpsertParams>(req.params) {
            Ok(p) => {
                let mut guard = core.lock().await;
                guard
                    .upsert_widget(&p.dir, None)
                    .await
                    .and_then(|s| serde_json::to_value(s).map_err(|e| e.to_string()))
            }
            Err(e) => Err(format!("invalid widget.upsert params: {e}")),
        },
        "widget.move" => match serde_json::from_value::<WidgetMoveParams>(req.params) {
            Ok(p) => {
                let mut guard = core.lock().await;
                guard
                    .move_widget(p)
                    .await
                    .and_then(|s| serde_json::to_value(s).map_err(|e| e.to_string()))
            }
            Err(e) => Err(format!("invalid widget.move params: {e}")),
        },
        "widget.reload" => {
            let Some(wid) = req.params.get("id").and_then(|v| v.as_str()) else {
                return RpcResponse {
                    id,
                    ok: false,
                    result: None,
                    error: Some("missing `id` parameter".into()),
                };
            };
            let mut guard = core.lock().await;
            guard
                .reload_widget(wid)
                .await
                .and_then(|s| serde_json::to_value(s).map_err(|e| e.to_string()))
        }
        "widget.rollback" => match serde_json::from_value::<WidgetRollbackParams>(req.params) {
            Ok(p) => {
                let mut guard = core.lock().await;
                guard
                    .rollback_widget(p)
                    .await
                    .and_then(|s| serde_json::to_value(s).map_err(|e| e.to_string()))
            }
            Err(e) => Err(format!("invalid widget.rollback params: {e}")),
        },
        "widget.remove" => {
            let Some(wid) = req.params.get("id").and_then(|v| v.as_str()) else {
                return RpcResponse {
                    id,
                    ok: false,
                    result: None,
                    error: Some("missing `id` parameter".into()),
                };
            };
            let mut guard = core.lock().await;
            let removed = guard.remove_widget(wid);
            Ok(json!({ "id": wid, "removed": removed }))
        }
        "widget.inspect" => match serde_json::from_value::<WidgetInspectParams>(req.params) {
            Ok(p) => {
                let guard = core.lock().await;
                guard
                    .inspect_widget(p)
                    .await
                    .and_then(|r| serde_json::to_value(r).map_err(|e| e.to_string()))
            }
            Err(e) => Err(format!("invalid widget.inspect params: {e}")),
        },
        "theme.get" => {
            let guard = core.lock().await;
            Ok(Value::Object(guard.theme.clone()))
        }
        "theme.set" => {
            let Some(obj) = req.params.as_object() else {
                return RpcResponse {
                    id,
                    ok: false,
                    result: None,
                    error: Some("theme.set expects a JSON object of theme tokens".into()),
                };
            };
            let mut guard = core.lock().await;
            for (k, v) in obj {
                if v.is_null() {
                    guard.theme.remove(k);
                } else {
                    guard.theme.insert(k.clone(), v.clone());
                }
            }
            let ids: Vec<String> = guard.widgets.keys().cloned().collect();
            for wid in ids {
                guard.rerender_live_widget(&wid);
            }
            guard.save_state();
            Ok(Value::Object(guard.theme.clone()))
        }
        "sensor.mock" => match serde_json::from_value::<SensorMockParams>(req.params) {
            Ok(p) => {
                let mut guard = core.lock().await;
                if let Some(data) = p.data {
                    guard.bus.set_mock(p.topic.clone(), data);
                } else {
                    guard.bus.clear_mock(&p.topic);
                }
                let ids: Vec<String> = guard.widgets.keys().cloned().collect();
                for wid in ids {
                    guard.rerender_live_widget(&wid);
                }
                Ok(json!({ "topic": p.topic, "updated": true }))
            }
            Err(e) => Err(format!("invalid sensor.mock params: {e}")),
        },
        "data.push" => {
            let Some(topic) = req.params.get("topic").and_then(|v| v.as_str()) else {
                return RpcResponse {
                    id,
                    ok: false,
                    result: None,
                    error: Some("missing `topic` parameter for data.push".into()),
                };
            };
            let data = req.params.get("data").cloned().unwrap_or(Value::Null);
            let ttl_ms = req.params.get("ttlMs").and_then(|v| v.as_u64());
            let mut guard = core.lock().await;
            guard.bus.publish_with_ttl(
                TopicEnvelope {
                    topic: topic.to_string(),
                    status: SourceStatus::Ok,
                    updated_at_ms: Local::now().timestamp_millis(),
                    latency_ms: 0,
                    data,
                    error: None,
                },
                ttl_ms,
            );
            let matching_ids: Vec<String> = guard
                .widgets
                .iter()
                .filter_map(|(wid, w)| {
                    if w.subscribed_topics().iter().any(|t| t == topic) {
                        Some(wid.clone())
                    } else {
                        None
                    }
                })
                .collect();
            for wid in matching_ids {
                guard.rerender_live_widget(&wid);
            }
            Ok(json!({ "topic": topic, "pushed": true, "ttlMs": ttl_ms }))
        }
        "widget.action" => {
            let Some(wid) = req.params.get("id").and_then(|v| v.as_str()) else {
                return RpcResponse {
                    id,
                    ok: false,
                    result: None,
                    error: Some("missing `id` parameter".into()),
                };
            };
            let Some(action_id) = req.params.get("action").and_then(|v| v.as_str()) else {
                return RpcResponse {
                    id,
                    ok: false,
                    result: None,
                    error: Some("missing `action` parameter".into()),
                };
            };
            let args = req.params.get("args").cloned().unwrap_or_else(|| json!({}));
            let mut guard = core.lock().await;
            guard.invoke_widget_action(wid, action_id, &args)
        }
        "group.list" => {
            let guard = core.lock().await;
            serde_json::to_value(guard.group_list()).map_err(|e| e.to_string())
        }
        "group.show" | "group.hide" => {
            let Some(group) = req.params.get("group").and_then(|v| v.as_str()) else {
                return RpcResponse {
                    id,
                    ok: false,
                    result: None,
                    error: Some("missing `group` parameter".into()),
                };
            };
            let visible = req.method == "group.show";
            let mut guard = core.lock().await;
            let ids = guard.set_group_visible(group, visible);
            Ok(json!({ "group": group, "visible": visible, "widgets": ids }))
        }
        "group.toggle" => {
            let Some(group) = req.params.get("group").and_then(|v| v.as_str()) else {
                return RpcResponse {
                    id,
                    ok: false,
                    result: None,
                    error: Some("missing `group` parameter".into()),
                };
            };
            let mut guard = core.lock().await;
            let (visible, ids) = guard.toggle_group(group);
            Ok(json!({ "group": group, "visible": visible, "widgets": ids }))
        }
        "group.reload" => {
            let Some(group) = req.params.get("group").and_then(|v| v.as_str()) else {
                return RpcResponse {
                    id,
                    ok: false,
                    result: None,
                    error: Some("missing `group` parameter".into()),
                };
            };
            let ids: Vec<String> = {
                let guard = core.lock().await;
                guard
                    .widgets
                    .values()
                    .filter(|w| w.manifest.groups.iter().any(|g| g == group))
                    .map(|w| w.id.clone())
                    .collect()
            };
            let mut guard = core.lock().await;
            for wid in &ids {
                let _ = guard.reload_widget(wid).await;
            }
            Ok(json!({ "group": group, "reloaded": ids }))
        }
        other => Err(format!("unknown RPC method `{other}`")),
    };

    match res {
        Ok(val) => RpcResponse {
            id,
            ok: true,
            result: Some(val),
            error: None,
        },
        Err(err) => RpcResponse {
            id,
            ok: false,
            result: None,
            error: Some(err),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::PipeClient;

    #[tokio::test]
    async fn daemon_named_pipe_lifecycle_upsert_move_inspect_rollback_stop() {
        let nonce = Local::now().timestamp_nanos_opt().unwrap_or(1);
        let pipe_name = format!(r"\\.\pipe\lightitup_test_{nonce}");
        let temp_dir = std::env::temp_dir().join(format!("lightitup-daemon-test-{nonce}"));
        let _ = fs::create_dir_all(&temp_dir);

        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("examples")
            .join("minimal-clock");

        let cfg = DaemonConfig {
            pipe_name: pipe_name.clone(),
            data_dir: temp_dir.clone(),
            enable_tray: false,
            restore_state: false,
            enforce_single_instance: false,
        };

        let server_handle = tokio::spawn(async move { run_daemon(cfg).await });

        // Wait briefly for pipe server to bind.
        let client = PipeClient::new(pipe_name.clone());
        let mut ready = false;
        for _ in 0..40 {
            if client.call("daemon.status", json!({})).await.is_ok() {
                ready = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(ready, "daemon Named Pipe failed to become ready");

        // 1. Upsert minimal-clock widget live.
        let upserted = client
            .call(
                "widget.upsert",
                json!({ "dir": manifest_dir.to_string_lossy() }),
            )
            .await
            .expect("widget.upsert should succeed");
        assert_eq!(upserted["id"], "minimal-clock");
        assert_eq!(upserted["revision"], 1);

        // 2. Move widget & check updated coords.
        let moved = client
            .call(
                "widget.move",
                json!({ "id": "minimal-clock", "x": 120, "y": 80 }),
            )
            .await
            .expect("widget.move should succeed");
        assert_eq!(moved["bounds"]["x"], 120);
        assert_eq!(moved["bounds"]["y"], 80);

        // 3. Reload to create revision 2, then inspect with PNG screenshot.
        let reloaded = client
            .call("widget.reload", json!({ "id": "minimal-clock" }))
            .await
            .expect("widget.reload should succeed");
        assert_eq!(reloaded["revision"], 2);

        let shot_path = temp_dir.join("inspect.png");
        let inspected = client
            .call(
                "widget.inspect",
                json!({
                    "id": "minimal-clock",
                    "screenshotPath": shot_path.to_string_lossy()
                }),
            )
            .await
            .expect("widget.inspect should succeed");
        assert_eq!(inspected["summary"]["id"], "minimal-clock");
        assert!(shot_path.exists(), "inspect screenshot should exist");
        assert!(fs::metadata(&shot_path).unwrap().len() > 500);

        // 4. Rollback to revision 1.
        let rolled = client
            .call("widget.rollback", json!({ "id": "minimal-clock" }))
            .await
            .expect("widget.rollback should succeed");
        assert_eq!(rolled["revision"], 1);

        // 5. Exercise `group.list`, `group.hide`, `group.show`, and interactive `widget.action`.
        let groups = client
            .call("group.list", json!({}))
            .await
            .expect("group.list should succeed");
        assert!(groups["desktop"].as_array().unwrap().iter().any(|v| v == "minimal-clock"));

        let hidden = client
            .call("group.hide", json!({ "group": "desktop" }))
            .await
            .expect("group.hide should succeed");
        assert_eq!(hidden["visible"], false);

        let shown = client
            .call("group.show", json!({ "group": "desktop" }))
            .await
            .expect("group.show should succeed");
        assert_eq!(shown["visible"], true);

        // Upsert an interactive markdown-tasks widget and invoke `widget.action`.
        let todo_dir = temp_dir.join("todo-widget");
        fs::create_dir_all(&todo_dir).unwrap();
        fs::write(todo_dir.join("notes.md"), "- [ ] Verify action\n").unwrap();
        fs::write(
            todo_dir.join("widget.toml"),
            r#"
id = "todo-test"
name = "Todo Test"
runtime = "declarative"
entry = "view.json"
groups = ["desktop"]

[[sources]]
id = "todos"
kind = "fs"
path = "notes.md"
parser = "markdown-tasks"

[[actions]]
id = "toggle_todo"
kind = "fs"
op = "toggle_markdown_task"
path = "notes.md"

[permissions]
sources = ["todos"]
actions = ["toggle_todo"]
"#,
        )
        .unwrap();
        fs::write(
            todo_dir.join("view.json"),
            r#"{"kind":"Box","style":{"width":140,"height":40},"children":[{"kind":"Text","text":"Done={{todos.completed}}"}]}"#,
        )
        .unwrap();

        client
            .call("widget.upsert", json!({ "dir": todo_dir.to_string_lossy() }))
            .await
            .expect("upsert declarative interactive widget");
        let act_res = client
            .call(
                "widget.action",
                json!({ "id": "todo-test", "action": "toggle_todo", "args": { "line": 1 } }),
            )
            .await
            .expect("widget.action should toggle markdown task");
        assert_eq!(act_res["checked"], true);
        let _ = client.call("widget.remove", json!({ "id": "todo-test" })).await;

        // 6. Remove widget & stop daemon cleanly.
        let removed = client
            .call("widget.remove", json!({ "id": "minimal-clock" }))
            .await
            .expect("widget.remove should succeed");
        assert_eq!(removed["removed"], true);

        let stopped = client
            .call("daemon.stop", json!({}))
            .await
            .expect("daemon.stop should succeed");
        assert_eq!(stopped["stopping"], true);

        let res = tokio::time::timeout(Duration::from_secs(5), server_handle)
            .await
            .expect("daemon should shut down promptly")
            .expect("daemon task should not panic");
        assert!(res.is_ok(), "daemon exited with error: {res:?}");

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[tokio::test]
    async fn soak_test_daemon_upsert_remove_cycles_bound_working_set() {
        let nonce = Local::now().timestamp_nanos_opt().unwrap_or(2);
        let pipe_name = format!(r"\\.\pipe\lightitup_soak_{nonce}");
        let temp_dir = std::env::temp_dir().join(format!("lightitup-daemon-soak-{nonce}"));
        let _ = fs::create_dir_all(&temp_dir);

        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("examples")
            .join("minimal-clock");

        let cfg = DaemonConfig {
            pipe_name: pipe_name.clone(),
            data_dir: temp_dir.clone(),
            enable_tray: false,
            restore_state: false,
            enforce_single_instance: false,
        };
        let server_handle = tokio::spawn(async move { run_daemon(cfg).await });

        let client = PipeClient::new(pipe_name);
        let mut ready = false;
        for _ in 0..40 {
            if client.call("daemon.status", json!({})).await.is_ok() {
                ready = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(ready, "daemon failed to start for soak test");

        let mut warm_rss = 0u64;
        for cycle in 0..10u32 {
            client
                .call(
                    "widget.upsert",
                    json!({ "dir": manifest_dir.to_string_lossy() }),
                )
                .await
                .expect("upsert should succeed");
            client
                .call("widget.remove", json!({ "id": "minimal-clock" }))
                .await
                .expect("remove should succeed");

            if cycle == 2 {
                let st = client.call("daemon.status", json!({})).await.unwrap();
                warm_rss = st["memoryWorkingSetBytes"].as_u64().unwrap_or(0);
            }
        }

        let final_st = client.call("daemon.status", json!({})).await.unwrap();
        let final_rss = final_st["memoryWorkingSetBytes"].as_u64().unwrap_or(0);
        let delta = final_rss.saturating_sub(warm_rss);
        assert!(
            delta < 25 * 1024 * 1024,
            "working set grew unexpectedly over 10 upsert/remove cycles: warm={warm_rss}, final={final_rss}, delta={delta}"
        );

        let _ = client.call("daemon.stop", json!({})).await;
        let _ = tokio::time::timeout(Duration::from_secs(5), server_handle).await;
        let _ = fs::remove_dir_all(&temp_dir);
    }
}
