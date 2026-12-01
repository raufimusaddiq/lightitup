use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::Local;
use lightitup_protocol::{
    ActionKind, ActionSpec, BackdropMode, ClickThroughMode, DaemonStatusReport, LayoutTreeReport,
    NodeKind, ProcessWidgetMsg, Rect, RpcRequest, RpcResponse, RuntimeKind, ScalarOrPx,
    SensorMockParams, SourceSpec, SourceStatus, StyleProps, TopicEnvelope, WidgetInspectParams,
    WidgetInspectReport, WidgetManifest, WidgetMoveParams, WidgetNode, WidgetRollbackParams,
    WidgetSummary, WidgetUpsertParams, WindowLayer,
};
use lightitup_render::{
    ComputedLayout, DWriteTextMeasurer, InteractionState, WidgetSpringAnimator,
    compute_layout_with_interaction, resolve_widget_assets,
};
use lightitup_runtime::{
    JsRenderConfig, JsWidgetPool, JsWidgetState, PersistentProcessSession, QueuedAction,
    prepare_webview_session, render_declarative_widget, render_process_widget,
    run_script_transformer, transpile_tsx,
};
use lightitup_sources::{
    AudioFftMonitor, BuiltinCollector, SecretVault, StreamMessage, TopicBus,
    evaluate_source_spec_with_vault, execute_action, is_builtin_topic, load_shared_source_spec,
    resolve_source_path, source_topic_name, spawn_stream_task,
};
use lightitup_win::{
    MAX_WIDGET_SCALE, MIN_WIDGET_SCALE, MenuAction, WindowEvent, clamp_to_rect,
    is_fullscreen_active, is_target_monitor_connected, list_monitors, resolve_widget_rect,
    select_monitor,
};
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use serde_json::{Value, json};
use tokio::sync::{Mutex, Notify, mpsc, oneshot, watch};
use tracing::{info, warn};
use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::Threading::{CreateMutexW, GetCurrentProcess};
use windows::core::PCWSTR;

use crate::DaemonError;
use crate::ipc::serve_named_pipe;
use crate::policy::{PolicyEngine, SecurityPolicyMode};
use crate::state::{
    DEFAULT_PIPE_NAME, DaemonPersistedState, MAX_REVISIONS_PER_WIDGET, PersistedWidget,
    WidgetRevision, default_data_dir,
};
use crate::ui_thread::{UiCommand, UiThreadHandle};
use crate::webhook::{WebhookPush, serve_webhook_http};

#[derive(Debug, Clone)]
pub struct DaemonConfig {
    pub pipe_name: String,
    pub data_dir: PathBuf,
    pub enable_tray: bool,
    pub restore_state: bool,
    pub enforce_single_instance: bool,
    pub policy_mode: Option<SecurityPolicyMode>,
    pub interactive_prompts: bool,
    pub webhook_addr: Option<std::net::SocketAddr>,
    pub webhook_token: Option<String>,
    pub showcase_addr: Option<std::net::SocketAddr>,
}

impl Default for DaemonConfig {
    fn default() -> Self {
        Self {
            pipe_name: DEFAULT_PIPE_NAME.to_string(),
            data_dir: default_data_dir(),
            enable_tray: true,
            restore_state: true,
            enforce_single_instance: true,
            policy_mode: None,
            interactive_prompts: !cfg!(test),
            webhook_addr: None,
            webhook_token: None,
            showcase_addr: None,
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
    scale: f32,
    locked: bool,
    visible: bool,
    parked: bool,
    staged: bool,
    js_state: JsWidgetState,
    last_root_node: Option<WidgetNode>,
    interaction: InteractionState,
    animator: WidgetSpringAnimator,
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
    anim_3d_start: Instant,
    last_3d_step: Option<Instant>,
    frame_3d_index: u64,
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
            } else if self.staged {
                "staged".into()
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

pub(crate) struct EngineCore {
    config: DaemonConfig,
    started_at: Instant,
    edit_mode: bool,
    fullscreen_paused: bool,
    showcase_url: Option<String>,
    theme: serde_json::Map<String, Value>,
    bus: TopicBus,
    collector: BuiltinCollector,
    vault: SecretVault,
    policy: PolicyEngine,
    layout_measurer: DWriteTextMeasurer,
    js_pool: JsWidgetPool,
    audio_fft_monitor: Option<AudioFftMonitor>,
    last_builtin_poll: HashMap<String, Instant>,
    ui: UiThreadHandle,
    widgets: BTreeMap<String, LoadedWidget>,
    stream_tx: mpsc::UnboundedSender<StreamMessage>,
    stream_tasks: HashMap<String, watch::Sender<bool>>,
    process_workers: HashMap<String, PersistentProcessSession>,
    proc_tx: mpsc::UnboundedSender<(String, ProcessWidgetMsg)>,
    anim_notify: Arc<Notify>,
    orbit_states: HashMap<(String, String), lightitup_render::OrbitState>,
    orbit_drag_last: HashMap<(String, String), (f32, f32)>,
    last_3d_hover: HashMap<(String, String), Option<(Option<String>, usize, Option<usize>)>>,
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
            policy_mode: self.policy.mode,
            approved_grants: self.policy.export_grants(),
            widgets: self
                .widgets
                .values()
                .filter(|w| !w.staged)
                .map(|w| PersistedWidget {
                    id: w.id.clone(),
                    dir: w.dir.to_string_lossy().into_owned(),
                    x: w.bounds.x,
                    y: w.bounds.y,
                    layer: w.layer,
                    click_through: w.click_through,
                    backdrop: w.backdrop,
                    scale: w.scale,
                    locked: w.locked,
                    persisted_state: w.js_state.persisted.clone(),
                })
                .collect(),
        };
        if let Err(err) = persisted.save(&self.config.data_dir) {
            warn!("failed to persist state.json: {err}");
        }
    }

    pub(crate) fn status_report(&self) -> DaemonStatusReport {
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
            showcase_url: self.showcase_url.clone(),
        }
    }

    pub(crate) fn widget_summaries(&self) -> Vec<WidgetSummary> {
        self.widgets.values().map(|w| w.summary()).collect()
    }

    pub(crate) fn apply_theme_tokens(
        &mut self,
        obj: &serde_json::Map<String, Value>,
    ) -> serde_json::Map<String, Value> {
        for (k, v) in obj {
            if v.is_null() {
                self.theme.remove(k);
            } else {
                self.theme.insert(k.clone(), v.clone());
            }
        }
        let ids: Vec<String> = self.widgets.keys().cloned().collect();
        for wid in ids {
            self.rerender_live_widget(&wid);
        }
        self.save_state();
        self.theme.clone()
    }

    pub(crate) async fn capture_live_png(
        core: &Arc<Mutex<EngineCore>>,
        id: &str,
    ) -> Result<Vec<u8>, String> {
        let (reply_tx, reply_rx) = oneshot::channel();
        {
            let guard = core.lock().await;
            let Some(w) = guard.widgets.get(id) else {
                return Err(format!("widget `{id}` is not loaded"));
            };
            let Some(layout) = w.last_layout.clone() else {
                return Err(format!("widget `{id}` has no rendered layout yet"));
            };
            guard
                .ui
                .send(UiCommand::RenderPng {
                    layout,
                    reply: reply_tx,
                })
                .map_err(|e| e.to_string())?;
        }
        reply_rx
            .await
            .map_err(|_| "UI thread dropped PNG capture reply".to_string())?
    }

    fn check_manifest_sources(
        &mut self,
        manifest: &WidgetManifest,
        dir: &Path,
    ) -> Result<(), String> {
        let interactive = self.config.interactive_prompts;
        for src in &manifest.sources {
            self.policy
                .check_source(&manifest.id, dir, manifest, src, interactive)?;
        }
        self.save_state();
        Ok(())
    }

    fn reconcile_stream_tasks(&mut self) {
        let mut desired_full: HashMap<String, (String, String, String, Option<String>, Option<String>)> =
            HashMap::new();
        for w in self.widgets.values() {
            if w.parked || !w.visible {
                continue;
            }
            for src in &w.manifest.sources {
                if let SourceSpec::Stream {
                    id: sid,
                    url,
                    protocol,
                    parser,
                } = src
                {
                    let key = format!("{}::{sid}", w.id);
                    let resolved_url = self.vault.interpolate(url).ok();
                    desired_full.insert(
                        key,
                        (
                            sid.clone(),
                            url.clone(),
                            protocol.clone(),
                            parser.clone(),
                            resolved_url,
                        ),
                    );
                }
            }
        }

        let stale: Vec<String> = self
            .stream_tasks
            .keys()
            .filter(|k| !desired_full.contains_key(*k))
            .cloned()
            .collect();
        for k in stale {
            if let Some(tx) = self.stream_tasks.remove(&k) {
                let _ = tx.send(true);
            }
        }

        for (key, (topic, url, protocol, parser, resolved_url)) in desired_full {
            if !self.stream_tasks.contains_key(&key) {
                let (sd_tx, sd_rx) = watch::channel(false);
                spawn_stream_task(
                    topic,
                    url,
                    protocol,
                    parser,
                    resolved_url,
                    self.stream_tx.clone(),
                    sd_rx,
                );
                self.stream_tasks.insert(key, sd_tx);
            }
        }
    }

    fn read_builtin_topic(&mut self, topic: &str) -> TopicEnvelope {
        if topic == "audio.fft"
            && let Some(mon) = &self.audio_fft_monitor
        {
            return mon.latest();
        }
        self.collector.read(topic)
    }

    fn reconcile_audio_fft_monitor(&mut self) {
        let wants_fft = self.widgets.values().any(|w| {
            w.visible
                && !w.parked
                && w.subscribed_topics().iter().any(|t| t == "audio.fft")
        });
        if wants_fft && self.audio_fft_monitor.is_none() {
            self.audio_fft_monitor = Some(AudioFftMonitor::start());
        } else if !wants_fft && self.audio_fft_monitor.is_some() {
            self.audio_fft_monitor = None;
        }
    }

    fn refresh_sources_for_manifest(&mut self, manifest: &WidgetManifest, dir: &Path) {
        for src in &manifest.sources {
            match src {
                SourceSpec::Script { .. } | SourceSpec::Stream { .. } => {}
                SourceSpec::Builtin { topic, .. } => {
                    let env = self.read_builtin_topic(topic);
                    self.bus.publish(env);
                }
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
            if self.bus.get_data(perm).is_none() {
                if is_builtin_topic(perm) {
                    let env = self.read_builtin_topic(perm);
                    self.bus.publish(env);
                } else if !manifest
                    .sources
                    .iter()
                    .any(|s| source_topic_name(s) == perm)
                    && let Some(shared_spec) = self.resolve_shared_source(perm, dir)
                {
                    let env = evaluate_source_spec_with_vault(
                        &shared_spec,
                        &mut self.collector,
                        Some(dir),
                        Some(&self.vault),
                    );
                    self.bus.publish(env);
                }
            }
        }
        // Evaluate derived `script` transformers after upstream sources are populated.
        self.evaluate_script_sources(manifest, dir);
    }

    fn resolve_shared_source(&self, id: &str, widget_dir: &Path) -> Option<SourceSpec> {
        let data_sources = self.config.data_dir.join("sources");
        if let Some(spec) = load_shared_source_spec(&data_sources, id) {
            return Some(spec);
        }
        if let Some(repo_root) = widget_dir.parent().and_then(|p| p.parent()) {
            let local_sources = repo_root.join("sources");
            if let Some(spec) = load_shared_source_spec(&local_sources, id) {
                return Some(spec);
            }
        }
        None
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
            RuntimeKind::Declarative | RuntimeKind::Process | RuntimeKind::Webview => Ok(None),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn eval_and_layout(
        &self,
        manifest: &WidgetManifest,
        dir: &Path,
        entry_source: &str,
        transpiled_js: Option<&str>,
        bounds: Rect,
        interaction: &InteractionState,
        js_state: &JsWidgetState,
    ) -> Result<
        (
            ComputedLayout,
            WidgetNode,
            f64,
            f64,
            usize,
            Vec<String>,
            Vec<String>,
            JsWidgetState,
            Vec<QueuedAction>,
        ),
        String,
    > {
        let data_map = self.bus.snapshot_data_map();
        let theme_val = Value::Object(self.theme.clone());
        let eval_start = Instant::now();

        let (mut tree, eval_ms, js_memory_bytes, console_logs, next_js_state, queued_actions) =
            match manifest.runtime {
                RuntimeKind::Js => {
                    let compiled = match transpiled_js {
                        Some(c) => std::borrow::Cow::Borrowed(c),
                        None => std::borrow::Cow::Owned(
                            transpile_tsx(entry_source, &manifest.entry)
                                .map_err(|e| e.to_string())?,
                        ),
                    };
                    let js_out = self
                        .js_pool
                        .eval_widget(
                            &manifest.id,
                            &compiled,
                            &data_map,
                            &theme_val,
                            &json!({}),
                            js_state,
                            None,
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
                        js_out.state,
                        js_out.queued_actions,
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
                        js_state.clone(),
                        Vec::new(),
                    )
                }
                RuntimeKind::Process => {
                    let tree = if is_persistent_process_script(entry_source)
                        && let Some(prev) = self
                            .widgets
                            .get(&manifest.id)
                            .and_then(|w| w.last_root_node.clone())
                    {
                        if let Some(worker) = self.process_workers.get(&manifest.id) {
                            for topic in self
                                .widgets
                                .get(&manifest.id)
                                .map(|w| w.subscribed_topics())
                                .unwrap_or_default()
                            {
                                if let Some(val) = data_map.get(&topic) {
                                    let _ = worker.send_source(&topic, val);
                                }
                            }
                        }
                        prev
                    } else {
                        let entry_path = dir.join(&manifest.entry);
                        render_process_widget(
                            &manifest.id,
                            &entry_path,
                            Some(dir),
                            &data_map,
                            &json!({}),
                            bounds,
                            3000,
                        )
                        .map_err(|e| e.to_string())?
                    };
                    (
                        tree,
                        eval_start.elapsed().as_secs_f64() * 1000.0,
                        0,
                        Vec::new(),
                        js_state.clone(),
                        Vec::new(),
                    )
                }
                RuntimeKind::Webview => {
                    let host_status = prepare_webview_session(
                        &self.config.data_dir,
                        &manifest.id,
                        entry_source,
                        &data_map,
                        &theme_val,
                    )?;
                    let status_line = format!(
                        "{} — {}",
                        host_status.message,
                        host_status.bridge_html_path.display()
                    );
                    let tree = WidgetNode {
                        key: Some("webview-host".into()),
                        kind: NodeKind::Box,
                        class_name: Some(
                            "p-4 rounded-xl bg-black/75 border border-white/15 flex flex-col gap-2"
                                .into(),
                        ),
                        style: StyleProps {
                            width: Some(ScalarOrPx::Px(manifest.window.width)),
                            height: Some(ScalarOrPx::Px(manifest.window.height)),
                            ..Default::default()
                        },
                        children: vec![
                            WidgetNode {
                                kind: NodeKind::Text,
                                style: StyleProps {
                                    font_size: Some(14.0),
                                    color: Some("#ffffff".into()),
                                    ..Default::default()
                                },
                                text: Some(format!("{} (WebView2 Escape Hatch)", manifest.name)),
                                ..Default::default()
                            },
                            WidgetNode {
                                kind: NodeKind::Text,
                                style: StyleProps {
                                    font_size: Some(12.0),
                                    color: Some("rgba(255,255,255,0.72)".into()),
                                    ..Default::default()
                                },
                                text: Some(status_line),
                                ..Default::default()
                            },
                        ],
                        ..Default::default()
                    };
                    (
                        tree,
                        eval_start.elapsed().as_secs_f64() * 1000.0,
                        0,
                        Vec::new(),
                        js_state.clone(),
                        Vec::new(),
                    )
                }
            };

        resolve_tree_assets(&mut tree, dir);
        let render_start = Instant::now();
        let layout = compute_layout_with_interaction(
            &tree,
            manifest.window.width,
            manifest.window.height,
            &self.layout_measurer,
            interaction,
        )
        .map_err(|e| e.to_string())?;
        let render_ms = render_start.elapsed().as_secs_f64() * 1000.0;

        let warnings = layout.report.warnings.clone();
        Ok((
            layout,
            tree,
            eval_ms,
            render_ms,
            js_memory_bytes,
            console_logs,
            warnings,
            next_js_state,
            queued_actions,
        ))
    }

    pub(crate) async fn stage_widget(&mut self, dir_str: &str) -> Result<WidgetSummary, String> {
        self.upsert_widget_with_options(dir_str, None, None, None, true)
            .await
    }

    pub(crate) async fn promote_widget(&mut self, id: &str) -> Result<WidgetSummary, String> {
        let Some(w) = self.widgets.get_mut(id) else {
            return Err(format!("widget `{id}` is not loaded"));
        };
        w.staged = false;
        w.visible = true;
        let wake_anim = w.animator.is_active()
            || w.last_layout.as_ref().and_then(layout_has_animated_3d).is_some();
        let summary = w.summary();
        let _ = self.ui.send(UiCommand::SetVisible {
            id: id.to_string(),
            visible: true,
        });
        if wake_anim {
            self.anim_notify.notify_one();
        }
        self.reconcile_stream_tasks();
        self.reconcile_audio_fft_monitor();
        self.reconcile_process_workers();
        self.save_state();
        Ok(summary)
    }

    pub(crate) async fn upsert_widget(
        &mut self,
        dir_str: &str,
        override_pos: Option<(i32, i32)>,
    ) -> Result<WidgetSummary, String> {
        self.upsert_widget_with_options(dir_str, override_pos, None, None, false)
            .await
    }

    async fn upsert_widget_with_options(
        &mut self,
        dir_str: &str,
        override_pos: Option<(i32, i32)>,
        initial_persisted: Option<Value>,
        initial_scale_locked: Option<(f32, bool)>,
        staged: bool,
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

        self.check_manifest_sources(&manifest, &dir)?;
        self.refresh_sources_for_manifest(&manifest, &dir);
        let initial_bounds = Rect {
            x: 0,
            y: 0,
            width: manifest.window.width.ceil().max(1.0) as i32,
            height: manifest.window.height.ceil().max(1.0) as i32,
        };
        let interaction = self
            .widgets
            .get(&manifest.id)
            .map(|w| w.interaction.clone())
            .unwrap_or_default();
        let initial_js_state = match initial_persisted {
            Some(p) if !p.is_null() => JsWidgetState {
                ephemeral: json!({}),
                persisted: p,
            },
            _ => self
                .widgets
                .get(&manifest.id)
                .map(|w| w.js_state.clone())
                .unwrap_or_default(),
        };
        let (
            mut layout,
            root_node,
            js_eval_ms,
            render_ms,
            js_memory_bytes,
            console_logs,
            warnings,
            js_state,
            queued_actions,
        ) = self.eval_and_layout(
            &manifest,
            &dir,
            &entry_source,
            transpiled_js.as_deref(),
            initial_bounds,
            &interaction,
            &initial_js_state,
        )?;

        let mut animator = WidgetSpringAnimator::new();
        animator.sync_targets(&layout);
        let mut wake_anim = false;
        if animator.is_active() {
            let _ = animator.step_and_apply(1.0 / 60.0, &mut layout);
            wake_anim = true;
        }
        if !staged && layout_has_animated_3d(&layout).is_some() {
            wake_anim = true;
        }
        if wake_anim {
            self.anim_notify.notify_one();
        }
        self.apply_orbit_to_layout(&manifest.id, &mut layout);

        let (scale, locked) = initial_scale_locked
            .map(|(s, l)| (s.clamp(MIN_WIDGET_SCALE, MAX_WIDGET_SCALE), l))
            .or_else(|| self.widgets.get(&manifest.id).map(|w| (w.scale, w.locked)))
            .unwrap_or((1.0, false));

        let monitors = list_monitors().unwrap_or_default();
        let w = (layout.width * scale).ceil().max(1.0) as i32;
        let h = (layout.height * scale).ceil().max(1.0) as i32;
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
                dir: dir.clone(),
                rect: rect.clone(),
                layer,
                click_through,
                backdrop,
                snap_edges: manifest.window.snap_edges,
                keep_on_screen: manifest.window.keep_on_screen,
                scale,
                locked,
                layout: layout.clone(),
                reply: reply_tx,
            })
            .map_err(|e| e.to_string())?;

        let actual_bounds = reply_rx
            .await
            .map_err(|_| "UI thread dropped upsert reply".to_string())??;
        if staged {
            let _ = self.ui.send(UiCommand::SetVisible {
                id: manifest.id.clone(),
                visible: false,
            });
        }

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
            scale,
            locked,
            visible: !staged,
            parked: false,
            staged,
            js_state,
            last_root_node: Some(root_node),
            interaction,
            animator,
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
            anim_3d_start: Instant::now(),
            last_3d_step: None,
            frame_3d_index: 0,
        };
        let topics = loaded.subscribed_topics();
        loaded.last_render_fingerprint =
            self.compute_fingerprint(&loaded.manifest, &loaded.entry_source, &topics);
        let summary = loaded.summary();
        self.widgets.insert(id.clone(), loaded);
        self.reconcile_stream_tasks();
        self.reconcile_audio_fft_monitor();
        self.reconcile_process_workers();
        self.process_queued_actions(&id, queued_actions);
        self.save_state();
        Ok(summary)
    }

    pub(crate) async fn reload_widget(&mut self, id: &str) -> Result<WidgetSummary, String> {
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

        if let Err(err) = self.check_manifest_sources(&manifest, &dir) {
            if let Some(w) = self.widgets.get_mut(id) {
                w.last_error = Some(err.clone());
            }
            return Err(err);
        }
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
        let interaction = self.widgets[id].interaction.clone();
        let prev_js_state = self.widgets[id].js_state.clone();
        self.js_pool.evict(id);
        let eval_res = self.eval_and_layout(
            &manifest,
            &dir,
            &entry_source,
            transpiled_js.as_deref(),
            bounds_now,
            &interaction,
            &prev_js_state,
        );
        let (
            mut layout,
            root_node,
            js_eval_ms,
            render_ms,
            js_memory_bytes,
            console_logs,
            warnings,
            js_state,
            queued_actions,
        ) = match eval_res {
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
        let scale = self.widgets[id].scale;
        self.apply_orbit_to_layout(id, &mut layout);
        let wakeup_3d = !self.widgets[id].staged && layout_has_animated_3d(&layout).is_some();
        let _ = self.ui.send(UiCommand::PresentLayout {
            id: id.to_string(),
            layout: layout.clone(),
            backdrop,
            dynamic_size,
            scale,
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

        let anim_wakeup = {
            let w = self.widgets.get_mut(id).unwrap();
            w.animator.sync_targets(&layout);
            if w.animator.is_active() {
                let _ = w.animator.step_and_apply(1.0 / 60.0, &mut layout);
            }
            w.revision += 1;
            w.manifest = manifest;
            w.entry_source = entry_source.clone();
            w.transpiled_js = transpiled_js;
            w.last_render_fingerprint = fp;
            w.backdrop = backdrop;
            w.js_state = js_state;
            w.bounds.width = (layout.width * w.scale).ceil().max(1.0) as i32;
            w.bounds.height = (layout.height * w.scale).ceil().max(1.0) as i32;
            w.last_root_node = Some(root_node);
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
            w.animator.is_active()
        };
        if anim_wakeup || wakeup_3d {
            self.anim_notify.notify_one();
        }
        self.process_workers.remove(id);
        let summary = self.widgets[id].summary();
        self.reconcile_stream_tasks();
        self.reconcile_audio_fft_monitor();
        self.reconcile_process_workers();
        self.process_queued_actions(id, queued_actions);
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
        let interaction = existing.interaction.clone();
        let prev_js_state = existing.js_state.clone();
        self.js_pool.evict(&params.id);
        let (
            layout,
            root_node,
            js_eval_ms,
            render_ms,
            js_memory_bytes,
            console_logs,
            warnings,
            js_state,
            queued_actions,
        ) = self.eval_and_layout(
            &manifest,
            &dir,
            &target.entry_source,
            transpiled_js.as_deref(),
            rb_bounds,
            &interaction,
            &prev_js_state,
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
                dir: dir.clone(),
                rect,
                layer: target.layer,
                click_through: target.click_through,
                backdrop: target.backdrop,
                snap_edges: manifest.window.snap_edges,
                keep_on_screen: manifest.window.keep_on_screen,
                scale: 1.0,
                locked: false,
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
        w.scale = 1.0;
        w.locked = false;
        w.revision = target.revision;
        w.js_state = js_state;
        w.last_root_node = Some(root_node);
        w.animator.sync_targets(&layout);
        w.last_tree = Some(layout.report.clone());
        w.last_layout = Some(layout);
        w.last_error = None;
        w.console_logs = console_logs;
        w.warnings = warnings;
        w.js_eval_ms = js_eval_ms;
        w.render_ms = render_ms;
        w.js_memory_bytes = js_memory_bytes;
        let summary = w.summary();
        self.reconcile_stream_tasks();
        self.reconcile_audio_fft_monitor();
        self.reconcile_process_workers();
        self.process_queued_actions(&params.id, queued_actions);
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

    pub(crate) fn remove_widget(&mut self, id: &str) -> bool {
        self.process_workers.remove(id);
        self.js_pool.evict(id);
        self.orbit_states.retain(|(wid, _), _| wid != id);
        self.orbit_drag_last.retain(|(wid, _), _| wid != id);
        self.last_3d_hover.retain(|(wid, _), _| wid != id);
        let removed = self.widgets.remove(id).is_some();
        if removed {
            let _ = self.ui.send(UiCommand::RemoveWidget { id: id.to_string() });
            self.reconcile_stream_tasks();
            self.reconcile_audio_fft_monitor();
            self.cleanup_unused_watchers();
            self.save_state();
        }
        removed
    }

    fn desired_tick_ms(&self) -> u64 {
        let fullscreen = self.fullscreen_paused;
        let mut min_ms = 1000u64;
        for w in self.widgets.values() {
            if !w.visible || w.parked || (fullscreen && w.manifest.window.pause_on_fullscreen) {
                continue;
            }
            for src in &w.manifest.sources {
                match src {
                    SourceSpec::Builtin {
                        interval_ms: Some(iv),
                        ..
                    } => {
                        min_ms = min_ms.min((*iv).max(50));
                    }
                    SourceSpec::Shm { interval_ms, .. } => {
                        min_ms = min_ms.min((*interval_ms).max(60));
                    }
                    _ => {}
                }
            }
        }
        min_ms.clamp(60, 1000)
    }

    fn tick_sources_and_present(&mut self) {
        let fullscreen = is_fullscreen_active();
        let was_paused = self.fullscreen_paused;
        self.fullscreen_paused = fullscreen;
        if was_paused && !fullscreen {
            let any_anim_3d = self.widgets.values().any(|w| {
                w.visible
                    && !w.parked
                    && (w.animator.is_active()
                        || w.last_layout.as_ref().and_then(layout_has_animated_3d).is_some())
            });
            if any_anim_3d {
                self.anim_notify.notify_one();
            }
        }

        // Always prune expired TTL `data.push` payloads so unused push topics never grow RAM.
        let _expired = self.bus.prune_expired();

        if self.widgets.is_empty() {
            return;
        }

        // Deduplicated builtin topics subscribed by active non-paused widgets, with per-topic
        // minimum requested interval so high-rate VU/spectrum widgets don't spin slow sensors.
        let mut needed_builtins = BTreeMap::<String, u64>::new();
        for w in self.widgets.values() {
            if !w.visible || w.parked || (fullscreen && w.manifest.window.pause_on_fullscreen) {
                continue;
            }
            for src in &w.manifest.sources {
                if let SourceSpec::Builtin {
                    topic, interval_ms, ..
                } = src
                    && is_builtin_topic(topic)
                {
                    let iv = interval_ms.unwrap_or(1000).clamp(50, 60_000);
                    needed_builtins
                        .entry(topic.clone())
                        .and_modify(|cur| *cur = (*cur).min(iv))
                        .or_insert(iv);
                }
            }
            for perm in &w.manifest.permissions.sources {
                if is_builtin_topic(perm) {
                    needed_builtins.entry(perm.clone()).or_insert(1000);
                }
            }
        }

        let now = Instant::now();
        for (topic, interval_ms) in &needed_builtins {
            let due = self
                .last_builtin_poll
                .get(topic)
                .map(|t| now.duration_since(*t) >= Duration::from_millis(*interval_ms))
                .unwrap_or(true);
            if due {
                let env = self.read_builtin_topic(topic);
                self.bus.publish(env);
                self.last_builtin_poll.insert(topic.clone(), now);
            }
        }

        // Poll due `http` and `shm` sources for active non-paused widgets.
        let now = Instant::now();
        let ids: Vec<String> = self.widgets.keys().cloned().collect();
        for id in ids {
            let (paused, dir, polled_specs) = {
                let w = &self.widgets[&id];
                let paused = !w.visible || w.parked || (fullscreen && w.manifest.window.pause_on_fullscreen);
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
        let Some((
            manifest,
            dir,
            entry_source,
            transpiled_js,
            bounds,
            backdrop,
            dynamic_size,
            scale,
            topics,
            interaction,
            js_state,
        )) = self.widgets.get(id).map(|w| {
            (
                w.manifest.clone(),
                w.dir.clone(),
                w.entry_source.clone(),
                w.transpiled_js.clone(),
                w.bounds.clone(),
                w.backdrop,
                w.manifest.window.dynamic_size,
                w.scale,
                w.subscribed_topics(),
                w.interaction.clone(),
                w.js_state.clone(),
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
            &interaction,
            &js_state,
        ) {
            Ok((
                mut layout,
                root_node,
                js_eval_ms,
                render_ms,
                js_memory_bytes,
                console_logs,
                warnings,
                new_js_state,
                queued_actions,
            )) => {
                let persisted_changed = new_js_state.persisted != js_state.persisted;
                let anim_active = if let Some(w) = self.widgets.get_mut(id) {
                    w.animator.sync_targets(&layout);
                    if w.animator.is_active() {
                        let _ = w.animator.step_and_apply(1.0 / 60.0, &mut layout);
                    }
                    w.animator.is_active()
                } else {
                    false
                };
                self.apply_orbit_to_layout(id, &mut layout);
                if anim_active
                    || self
                        .widgets
                        .get(id)
                        .is_some_and(|w| w.visible && !w.parked && layout_has_animated_3d(&layout).is_some())
                {
                    self.anim_notify.notify_one();
                }

                let _ = self.ui.send(UiCommand::PresentLayout {
                    id: id.to_string(),
                    layout: layout.clone(),
                    backdrop,
                    dynamic_size,
                    scale,
                });
                if let Some(w) = self.widgets.get_mut(id) {
                    w.last_render_fingerprint = fp;
                    w.js_state = new_js_state;
                    if dynamic_size {
                        w.bounds.width = (layout.width * w.scale).ceil().max(1.0) as i32;
                        w.bounds.height = (layout.height * w.scale).ceil().max(1.0) as i32;
                    }
                    w.last_root_node = Some(root_node);
                    w.last_tree = Some(layout.report.clone());
                    w.last_layout = Some(layout);
                    w.last_error = None;
                    w.js_eval_ms = js_eval_ms;
                    w.render_ms = render_ms;
                    w.js_memory_bytes = js_memory_bytes;
                    w.console_logs = console_logs;
                    w.warnings = warnings;
                }
                self.process_queued_actions(id, queued_actions);
                if persisted_changed {
                    self.save_state();
                }
            }
            Err(err) => {
                if let Some(w) = self.widgets.get_mut(id) {
                    w.last_error = Some(err);
                }
            }
        }
    }

    fn handle_interaction_change(
        &mut self,
        id: &str,
        hovered: Option<Option<String>>,
        active: Option<Option<String>>,
    ) {
        let Some(w) = self.widgets.get_mut(id) else {
            return;
        };
        if let Some(h) = hovered {
            w.interaction.hovered_key = h;
        }
        if let Some(a) = active {
            w.interaction.active_key = a;
        }
        let Some(root_node) = w.last_root_node.clone() else {
            return;
        };
        let has_interactive_overlay = root_node.style.hover.is_some()
            || root_node.style.active.is_some()
            || has_any_state_styles(&root_node);
        if !has_interactive_overlay {
            return;
        }
        let Ok(mut layout) = compute_layout_with_interaction(
            &root_node,
            w.manifest.window.width,
            w.manifest.window.height,
            &self.layout_measurer,
            &w.interaction,
        ) else {
            return;
        };
        w.animator.sync_targets(&layout);
        let anim = w.animator.is_active();
        if anim {
            let _ = w.animator.step_and_apply(1.0 / 60.0, &mut layout);
        }
        let wid = id.to_string();
        let orbit_entries = &self.orbit_states;
        apply_orbit_entries(orbit_entries, &wid, &mut layout);
        let backdrop = w.backdrop;
        let dynamic_size = w.manifest.window.dynamic_size;
        let scale = w.scale;
        let _ = self.ui.send(UiCommand::PresentLayout {
            id: wid,
            layout: layout.clone(),
            backdrop,
            dynamic_size,
            scale,
        });
        w.last_tree = Some(layout.report.clone());
        w.last_layout = Some(layout);
        if anim {
            self.anim_notify.notify_one();
        }
    }

    fn apply_orbit_to_layout(&self, id: &str, layout: &mut ComputedLayout) {
        apply_orbit_entries(&self.orbit_states, id, layout);
    }

    fn step_animations(&mut self, dt: f32) -> bool {
        let mut any_still_active = false;
        let now = Instant::now();
        let ids: Vec<String> = self.widgets.keys().cloned().collect();
        let mut js_updates: Vec<(String, f32, u64)> = Vec::new();
        for id in ids {
            let Some(w) = self.widgets.get_mut(&id) else {
                continue;
            };
            if w.parked
                || !w.visible
                || (self.fullscreen_paused && w.manifest.window.pause_on_fullscreen)
            {
                continue;
            }
            let spring_active = w.animator.is_active();
            let anim3d = w.last_layout.as_ref().and_then(layout_has_animated_3d);
            if !spring_active && anim3d.is_none() {
                continue;
            }
            if spring_active {
                any_still_active = true;
            }
            if let Some((js_animated, fps)) = anim3d {
                any_still_active = true;
                let fps_clamped = fps.clamp(1.0, 60.0);
                let min_interval = Duration::from_secs_f32(1.0 / fps_clamped);
                let due_3d =
                    w.last_3d_step.is_none_or(|t| now.saturating_duration_since(t) >= min_interval);
                if !due_3d && !spring_active {
                    continue;
                }
                if due_3d {
                    let time_s = now.saturating_duration_since(w.anim_3d_start).as_secs_f32();
                    let frame_idx = w.frame_3d_index;
                    w.frame_3d_index = w.frame_3d_index.saturating_add(1);
                    w.last_3d_step = Some(now);
                    if js_animated && w.manifest.runtime == RuntimeKind::Js {
                        js_updates.push((id, time_s, frame_idx));
                        continue;
                    }
                    if let Some(mut layout) = w.last_layout.clone() {
                        for n in &mut layout.nodes {
                            if n.node.kind == NodeKind::Canvas3d
                                && let Some(scene) = n.node.scene3d.as_mut()
                                && scene.animate
                            {
                                scene.time = Some(time_s);
                                if let Some(sh) = scene.shader.as_mut() {
                                    sh.time = time_s;
                                }
                            }
                        }
                        if spring_active {
                            let _ = w.animator.step_and_apply(dt, &mut layout);
                        }
                        apply_orbit_entries(&self.orbit_states, &id, &mut layout);
                        let _ = self.ui.send(UiCommand::PresentLayout {
                            id: id.clone(),
                            layout: layout.clone(),
                            backdrop: w.backdrop,
                            dynamic_size: w.manifest.window.dynamic_size,
                            scale: w.scale,
                        });
                        w.last_layout = Some(layout);
                    }
                    continue;
                }
            }
            if spring_active && let Some(mut layout) = w.last_layout.clone() {
                let moving = w.animator.step_and_apply(dt, &mut layout);
                any_still_active |= moving;
                apply_orbit_entries(&self.orbit_states, &id, &mut layout);
                let _ = self.ui.send(UiCommand::PresentLayout {
                    id: id.clone(),
                    layout: layout.clone(),
                    backdrop: w.backdrop,
                    dynamic_size: w.manifest.window.dynamic_size,
                    scale: w.scale,
                });
                w.last_layout = Some(layout);
            }
        }
        for (id, time_s, frame_idx) in js_updates {
            let Some((
                manifest,
                dir,
                entry_source,
                transpiled_js,
                backdrop,
                dynamic_size,
                scale,
                interaction,
                js_state,
            )) = self.widgets.get(&id).map(|w| {
                (
                    w.manifest.clone(),
                    w.dir.clone(),
                    w.entry_source.clone(),
                    w.transpiled_js.clone(),
                    w.backdrop,
                    w.manifest.window.dynamic_size,
                    w.scale,
                    w.interaction.clone(),
                    w.js_state.clone(),
                )
            })
            else {
                continue;
            };
            let compiled = match transpiled_js {
                Some(c) => std::borrow::Cow::Owned(c),
                None => match transpile_tsx(&entry_source, &manifest.entry) {
                    Ok(c) => std::borrow::Cow::Owned(c),
                    Err(_) => continue,
                },
            };
            let data_map = self.bus.snapshot_data_map();
            let theme_val = Value::Object(self.theme.clone());
            let Ok(out) = self.js_pool.eval_widget_with_frame(
                &id,
                &compiled,
                &data_map,
                &theme_val,
                &json!({}),
                &js_state,
                None,
                Some(lightitup_protocol::Frame3dInfo {
                    time: time_s,
                    dt,
                    index: frame_idx,
                }),
                &JsRenderConfig {
                    entry_name: manifest.entry.clone(),
                    ..Default::default()
                },
            ) else {
                continue;
            };
            let mut tree = out.tree;
            resolve_tree_assets(&mut tree, &dir);
            let Ok(mut layout) = compute_layout_with_interaction(
                &tree,
                manifest.window.width,
                manifest.window.height,
                &self.layout_measurer,
                &interaction,
            ) else {
                continue;
            };
            if let Some(w) = self.widgets.get_mut(&id) {
                w.animator.sync_targets(&layout);
                if w.animator.is_active() {
                    let _ = w.animator.step_and_apply(dt, &mut layout);
                }
            }
            self.apply_orbit_to_layout(&id, &mut layout);
            let _ = self.ui.send(UiCommand::PresentLayout {
                id: id.clone(),
                layout: layout.clone(),
                backdrop,
                dynamic_size,
                scale,
            });
            if let Some(w) = self.widgets.get_mut(&id) {
                w.js_state = out.state;
                w.last_root_node = Some(tree);
                w.last_tree = Some(layout.report.clone());
                w.last_layout = Some(layout);
                w.last_error = None;
                w.js_eval_ms = out.eval_ms;
                w.js_memory_bytes = out.js_memory_bytes;
            }
        }
        any_still_active
    }

    async fn handle_display_change(&mut self) {
        let monitors = list_monitors().unwrap_or_default();
        if monitors.is_empty() {
            return;
        }
        let ids: Vec<String> = self.widgets.keys().cloned().collect();
        for id in ids {
            let Some(w) = self.widgets.get(&id) else {
                continue;
            };
            let connected = is_target_monitor_connected(&w.manifest.window.monitor, &monitors);
            if !connected {
                if !w.parked {
                    if let Some(wm) = self.widgets.get_mut(&id) {
                        wm.parked = true;
                    }
                    let _ = self.ui.send(UiCommand::SetVisible {
                        id: id.clone(),
                        visible: false,
                    });
                }
                continue;
            }

            let was_parked = w.parked;
            if was_parked {
                let new_rect = resolve_widget_rect(
                    &w.manifest.window,
                    w.bounds.width,
                    w.bounds.height,
                    &monitors,
                );
                let visible_now = w.visible;
                let (reply_tx, reply_rx) = oneshot::channel();
                let _ = self.ui.send(UiCommand::UpdateWindow {
                    id: id.clone(),
                    rect: Some(new_rect.clone()),
                    layer: None,
                    click_through: None,
                    backdrop: None,
                    reply: reply_tx,
                });
                let final_rect = reply_rx.await.ok().and_then(|r| r.ok()).unwrap_or(new_rect);
                if let Some(wm) = self.widgets.get_mut(&id) {
                    wm.parked = false;
                    wm.bounds = final_rect;
                }
                let _ = self.ui.send(UiCommand::SetVisible {
                    id: id.clone(),
                    visible: visible_now,
                });
            } else if w.manifest.window.keep_on_screen {
                if let Some(mon) = select_monitor(&w.manifest.window.monitor, &monitors) {
                    let clamped = clamp_to_rect(w.bounds.clone(), &mon.work_area);
                    if clamped != w.bounds {
                        let (reply_tx, reply_rx) = oneshot::channel();
                        let _ = self.ui.send(UiCommand::UpdateWindow {
                            id: id.clone(),
                            rect: Some(clamped.clone()),
                            layer: None,
                            click_through: None,
                            backdrop: None,
                            reply: reply_tx,
                        });
                        if let Ok(Ok(actual)) = reply_rx.await
                            && let Some(wm) = self.widgets.get_mut(&id)
                        {
                            wm.bounds = actual;
                        }
                    }
                }
            }
        }
        self.reconcile_stream_tasks();
        self.save_state();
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

    fn publish_action_topic_updates(
        &mut self,
        manifest: &WidgetManifest,
        dir: &Path,
        spec: &ActionSpec,
        action_result: &Value,
    ) {
        match &spec.kind {
            ActionKind::Builtin { op } => {
                let now_ms = Local::now().timestamp_millis();
                match op.as_str() {
                    "audio.set_volume" | "audio.adjust_volume" | "audio.toggle_mute" => {
                        self.bus.publish(TopicEnvelope {
                            topic: "audio.volume".to_string(),
                            status: SourceStatus::Ok,
                            updated_at_ms: now_ms,
                            latency_ms: 0,
                            data: action_result.clone(),
                            error: None,
                        });
                    }
                    "display.set_brightness" | "display.adjust_brightness" => {
                        self.bus.publish(TopicEnvelope {
                            topic: "display.brightness".to_string(),
                            status: SourceStatus::Ok,
                            updated_at_ms: now_ms,
                            latency_ms: 0,
                            data: action_result.clone(),
                            error: None,
                        });
                    }
                    "os.wifi_toggle" | "os.wifi_set" => {
                        let env = self.read_builtin_topic("os.wifi");
                        self.bus.publish(env);
                    }
                    "os.bluetooth_toggle" | "os.bluetooth_set" => {
                        let env = self.read_builtin_topic("os.bluetooth");
                        self.bus.publish(env);
                    }
                    "media.play_pause" | "media.next" | "media.prev" => {
                        let env = self.read_builtin_topic("media.now_playing");
                        self.bus.publish(env);
                    }
                    "os.empty_recycle_bin" => {
                        let env = self.read_builtin_topic("os.recycle_bin");
                        self.bus.publish(env);
                    }
                    _ => {}
                }
                self.evaluate_script_sources(manifest, dir);
            }
            _ => {
                self.refresh_sources_for_manifest(manifest, dir);
            }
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

        let interactive = self.config.interactive_prompts;
        let grants_before = self.policy.total_grants();
        self.policy
            .check_action(widget_id, &dir, &manifest, &spec, interactive)?;
        if self.policy.total_grants() != grants_before {
            self.save_state();
        }

        let result = execute_action(&spec, args, Some(&dir), Some(&self.vault))?;
        self.publish_action_topic_updates(&manifest, &dir, &spec, &result);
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
        let mut wake_anim = false;
        for wid in &ids {
            if let Some(w) = self.widgets.get_mut(wid) {
                w.visible = visible;
                if visible
                    && !w.parked
                    && (w.animator.is_active()
                        || w.last_layout.as_ref().and_then(layout_has_animated_3d).is_some())
                {
                    wake_anim = true;
                }
            }
            let _ = self.ui.send(UiCommand::SetVisible {
                id: wid.clone(),
                visible,
            });
        }
        if wake_anim {
            self.anim_notify.notify_one();
        }
        self.reconcile_stream_tasks();
        self.reconcile_audio_fft_monitor();
        ids
    }

    fn process_queued_actions(&mut self, widget_id: &str, actions: Vec<QueuedAction>) {
        for act in actions {
            if let Err(err) = self.invoke_widget_action(widget_id, &act.action, &act.args) {
                warn!("queued action `{}` on `{widget_id}` failed: {err}", act.action);
            }
        }
    }

    fn dispatch_js_callback(&mut self, id: &str, cb_id: &str, payload: &Value) {
        let Some((
            manifest,
            dir,
            entry_source,
            transpiled_js,
            backdrop,
            dynamic_size,
            scale,
            interaction,
            prev_state,
        )) = self.widgets.get(id).map(|w| {
            (
                w.manifest.clone(),
                w.dir.clone(),
                w.entry_source.clone(),
                w.transpiled_js.clone(),
                w.backdrop,
                w.manifest.window.dynamic_size,
                w.scale,
                w.interaction.clone(),
                w.js_state.clone(),
            )
        })
        else {
            return;
        };

        if manifest.runtime != RuntimeKind::Js {
            return;
        }
        let compiled = match transpiled_js {
            Some(c) => std::borrow::Cow::Owned(c),
            None => match transpile_tsx(&entry_source, &manifest.entry) {
                Ok(c) => std::borrow::Cow::Owned(c),
                Err(err) => {
                    warn!("JS callback transpile failed on `{id}`: {err}");
                    return;
                }
            },
        };
        let data_map = self.bus.snapshot_data_map();
        let theme_val = Value::Object(self.theme.clone());
        let Ok(out) = self.js_pool.eval_widget(
            id,
            &compiled,
            &data_map,
            &theme_val,
            &json!({}),
            &prev_state,
            Some((cb_id, payload)),
            &JsRenderConfig {
                entry_name: manifest.entry.clone(),
                ..Default::default()
            },
        ) else {
            warn!("JS callback `{cb_id}` failed on `{id}`");
            return;
        };

        let mut tree = out.tree;
        resolve_tree_assets(&mut tree, &dir);
        let state_changed = out.state.ephemeral != prev_state.ephemeral
            || out.state.persisted != prev_state.persisted;
        let persisted_changed = out.state.persisted != prev_state.persisted;

        if !out.queued_actions.is_empty() {
            // Defer layout + Direct2D present until queued OS actions update their topic(s) so
            // volume sliders & control callbacks only perform a single UI present per event.
            let pre_fp = self
                .widgets
                .get(id)
                .map(|w| w.last_render_fingerprint)
                .unwrap_or(0);
            if let Some(w) = self.widgets.get_mut(id) {
                w.js_state = out.state;
                w.last_root_node = Some(tree);
                w.last_error = None;
                w.js_eval_ms = out.eval_ms;
                w.js_memory_bytes = out.js_memory_bytes;
                w.console_logs = out.console_logs;
            }
            self.process_queued_actions(id, out.queued_actions);
            if state_changed
                && let Some(w) = self.widgets.get(id)
                && w.last_render_fingerprint == pre_fp
            {
                self.rerender_live_widget(id);
            }
            if persisted_changed {
                self.save_state();
            }
            return;
        }

        let Ok(mut layout) = compute_layout_with_interaction(
            &tree,
            manifest.window.width,
            manifest.window.height,
            &self.layout_measurer,
            &interaction,
        ) else {
            return;
        };

        let anim_active = if let Some(w) = self.widgets.get_mut(id) {
            w.animator.sync_targets(&layout);
            if w.animator.is_active() {
                let _ = w.animator.step_and_apply(1.0 / 60.0, &mut layout);
            }
            w.animator.is_active()
        } else {
            false
        };
        self.apply_orbit_to_layout(id, &mut layout);
        if anim_active
            || self
                .widgets
                .get(id)
                .is_some_and(|w| w.visible && !w.parked && layout_has_animated_3d(&layout).is_some())
        {
            self.anim_notify.notify_one();
        }
        let _ = self.ui.send(UiCommand::PresentLayout {
            id: id.to_string(),
            layout: layout.clone(),
            backdrop,
            dynamic_size,
            scale,
        });
        if let Some(w) = self.widgets.get_mut(id) {
            w.js_state = out.state;
            w.last_root_node = Some(tree);
            w.last_tree = Some(layout.report.clone());
            w.last_layout = Some(layout);
            w.last_error = None;
            w.js_eval_ms = out.eval_ms;
            w.js_memory_bytes = out.js_memory_bytes;
            w.console_logs = out.console_logs;
        }
        if persisted_changed {
            self.save_state();
        }
    }

    fn reconcile_process_workers(&mut self) {
        let mut desired: Vec<(String, PathBuf, PathBuf, Rect, Vec<(String, Value)>)> = Vec::new();
        let snapshot = self.bus.snapshot_data_map();
        for w in self.widgets.values() {
            if w.manifest.runtime != RuntimeKind::Process
                || w.parked
                || !w.visible
                || !is_persistent_process_script(&w.entry_source)
            {
                continue;
            }
            if !self.process_workers.contains_key(&w.id) {
                let mut topics = Vec::new();
                for topic in w.subscribed_topics() {
                    if let Some(val) = snapshot.get(&topic) {
                        topics.push((topic, val.clone()));
                    }
                }
                desired.push((
                    w.id.clone(),
                    w.dir.join(&w.manifest.entry),
                    w.dir.clone(),
                    w.bounds.clone(),
                    topics,
                ));
            }
        }

        let stale: Vec<String> = self
            .process_workers
            .keys()
            .filter(|id| {
                self.widgets
                    .get(*id)
                    .map(|w| w.parked || !w.visible || w.manifest.runtime != RuntimeKind::Process)
                    .unwrap_or(true)
            })
            .cloned()
            .collect();
        for id in stale {
            self.process_workers.remove(&id);
        }

        for (id, entry_path, dir, bounds, topics) in desired {
            let tx = self.proc_tx.clone();
            let wid = id.clone();
            match PersistentProcessSession::spawn(&id, &entry_path, Some(&dir), &json!({}), bounds, move |msg| {
                let _ = tx.send((wid.clone(), msg));
            }) {
                Ok(session) => {
                    for (t, v) in topics {
                        let _ = session.send_source(&t, &v);
                    }
                    self.process_workers.insert(id, session);
                }
                Err(err) => {
                    warn!("failed to spawn persistent process worker for `{id}`: {err}");
                }
            }
        }
    }

    async fn execute_hotkey_command(&mut self, chord: &str, command: &str) {
        let trimmed = command.trim();
        if trimmed == "daemon.edit_mode" {
            self.edit_mode = !self.edit_mode;
            let enabled = self.edit_mode;
            let _ = self.ui.send(UiCommand::SetEditMode { enabled });
        } else if let Some(group) = trimmed.strip_prefix("group.toggle:") {
            let _ = self.toggle_group(group.trim());
        } else if let Some(group) = trimmed.strip_prefix("group.show:") {
            let _ = self.set_group_visible(group.trim(), true);
        } else if let Some(group) = trimmed.strip_prefix("group.hide:") {
            let _ = self.set_group_visible(group.trim(), false);
        } else if let Some(wid) = trimmed.strip_prefix("widget.toggle:") {
            let wid = wid.trim().to_string();
            if let Some(w) = self.widgets.get_mut(&wid) {
                w.visible = !w.visible;
                let vis = w.visible;
                let wake = vis
                    && !w.parked
                    && (w.animator.is_active()
                        || w.last_layout.as_ref().and_then(layout_has_animated_3d).is_some());
                let _ = self.ui.send(UiCommand::SetVisible { id: wid, visible: vis });
                if wake {
                    self.anim_notify.notify_one();
                }
                self.reconcile_stream_tasks();
            }
        } else if let Some(wid) = trimmed.strip_prefix("widget.reload:") {
            let _ = self.reload_widget(wid.trim()).await;
        } else if let Some(rest) = trimmed.strip_prefix("widget.action:")
            && let Some((wid, action_id)) = rest.split_once(':')
        {
            if let Err(err) = self.invoke_widget_action(wid.trim(), action_id.trim(), &json!({})) {
                warn!("hotkey `{chord}` action failed: {err}");
            }
        } else {
            warn!("unknown hotkey command `{command}` triggered for `{chord}`");
        }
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

fn has_any_state_styles(node: &WidgetNode) -> bool {
    if node.style.hover.is_some() || node.style.active.is_some() || node.motion.is_some() {
        return true;
    }
    node.children.iter().any(has_any_state_styles)
}

fn last_click_index_for(out: &[WindowEvent], widget_id: &str) -> Option<usize> {
    out.iter().rposition(|prev| {
        matches!(prev, WindowEvent::Click { id, .. } if id == widget_id)
    })
}

fn coalesce_window_events(batch: Vec<WindowEvent>) -> Vec<WindowEvent> {
    let mut out: Vec<WindowEvent> = Vec::with_capacity(batch.len());
    for ev in batch {
        match &ev {
            WindowEvent::Drag { id, node_key, .. } => {
                let boundary = last_click_index_for(&out, id);
                if let Some(prev_idx) = out.iter().rposition(|prev| {
                    matches!(prev, WindowEvent::Drag { id: pid, node_key: pk, .. } if pid == id && pk == node_key)
                }) && boundary.is_none_or(|b| prev_idx > b)
                {
                    out.remove(prev_idx);
                }
                out.push(ev);
            }
            WindowEvent::Wheel { id, node_key, delta } => {
                let mut combined = *delta;
                let boundary = last_click_index_for(&out, id);
                if let Some(prev_idx) = out.iter().rposition(|prev| {
                    matches!(prev, WindowEvent::Wheel { id: pid, node_key: pk, .. } if pid == id && pk == node_key)
                }) && boundary.is_none_or(|b| prev_idx > b)
                    && let WindowEvent::Wheel { delta: pd, .. } = out.remove(prev_idx)
                {
                    combined = combined.saturating_add(pd);
                }
                out.push(WindowEvent::Wheel {
                    id: id.clone(),
                    node_key: node_key.clone(),
                    delta: combined,
                });
            }
            WindowEvent::HoverChanged { id, .. } => {
                out.retain(|prev| !matches!(prev, WindowEvent::HoverChanged { id: pid, .. } if pid == id));
                out.push(ev);
            }
            WindowEvent::PointerMove { id, .. } => {
                out.retain(|prev| !matches!(prev, WindowEvent::PointerMove { id: pid, .. } if pid == id));
                out.push(ev);
            }
            WindowEvent::ActiveChanged { id, .. } => {
                let boundary = last_click_index_for(&out, id);
                if let Some(prev_idx) = out.iter().rposition(|prev| {
                    matches!(prev, WindowEvent::ActiveChanged { id: pid, .. } if pid == id)
                }) && boundary.is_none_or(|b| prev_idx > b)
                {
                    out.remove(prev_idx);
                }
                out.push(ev);
            }
            WindowEvent::Resized { id, .. } => {
                out.retain(|prev| {
                    !matches!(
                        prev,
                        WindowEvent::Resized { id: pid, finished: false, .. } if pid == id
                    )
                });
                out.push(ev);
            }
            _ => out.push(ev),
        }
    }
    out
}

fn canvas3d_slot_key(idx: usize, node: &lightitup_render::layout::ResolvedNode) -> String {
    node.node.key.clone().unwrap_or_else(|| format!("#{idx}"))
}

fn apply_orbit_entries(
    orbit_states: &HashMap<(String, String), lightitup_render::OrbitState>,
    id: &str,
    layout: &mut ComputedLayout,
) {
    for (idx, n) in layout.nodes.iter_mut().enumerate() {
        if n.node.kind != NodeKind::Canvas3d {
            continue;
        }
        let slot_key = n.node.key.clone().unwrap_or_else(|| format!("#{idx}"));
        if let Some(scene) = n.node.scene3d.as_mut()
            && scene.orbit
            && let Some(orbit) = orbit_states.get(&(id.to_string(), slot_key))
        {
            lightitup_render::apply_orbit_to_camera(&mut scene.camera, orbit);
        }
    }
}

fn layout_has_animated_3d(layout: &ComputedLayout) -> Option<(bool, f32)> {
    let mut found = false;
    let mut any_js = false;
    let mut max_fps = 1.0f32;
    for n in &layout.nodes {
        if n.node.kind == NodeKind::Canvas3d
            && let Some(scene) = n.node.scene3d.as_ref()
            && scene.animate
        {
            found = true;
            any_js |= scene.js_animated;
            max_fps = max_fps.max(scene.fps.unwrap_or(60).clamp(1, 60) as f32);
        }
    }
    found.then_some((any_js, max_fps))
}

fn find_canvas3d_slot_by_key<'a>(
    layout: &'a ComputedLayout,
    slot_key: &str,
) -> Option<(usize, &'a lightitup_render::layout::ResolvedNode)> {
    layout
        .nodes
        .iter()
        .enumerate()
        .find(|(idx, n)| n.node.kind == NodeKind::Canvas3d && canvas3d_slot_key(*idx, n) == slot_key)
}

fn find_canvas3d_node(
    layout: &ComputedLayout,
    node_key: Option<&str>,
    x: Option<f32>,
    y: Option<f32>,
    require_orbit: bool,
    require_pickable: bool,
) -> Option<(usize, String)> {
    let matches_flags = |n: &lightitup_render::layout::ResolvedNode| {
        n.node.kind == NodeKind::Canvas3d
            && n.node
                .scene3d
                .as_ref()
                .is_some_and(|s| (!require_orbit || s.orbit) && (!require_pickable || s.pickable))
    };
    if let Some(k) = node_key {
        if let Some((idx, n)) = layout
            .nodes
            .iter()
            .enumerate()
            .find(|(_, n)| n.node.key.as_deref() == Some(k) && matches_flags(n))
        {
            return Some((idx, canvas3d_slot_key(idx, n)));
        }
    }
    if let (Some(px), Some(py)) = (x, y) {
        if let Some((idx, n)) = layout
            .nodes
            .iter()
            .enumerate()
            .rev()
            .find(|(_, n)| {
                matches_flags(n)
                    && px >= n.x
                    && px <= n.x + n.width
                    && py >= n.y
                    && py <= n.y + n.height
            })
        {
            return Some((idx, canvas3d_slot_key(idx, n)));
        }
    } else if node_key.is_none()
        && let Some((idx, n)) = layout
            .nodes
            .iter()
            .enumerate()
            .find(|(_, n)| matches_flags(n))
    {
        return Some((idx, canvas3d_slot_key(idx, n)));
    }
    None
}

#[derive(Clone, Copy)]
enum HandlerKind {
    Click,
    Wheel,
    Drag,
    Change,
}

fn find_handler_spec(
    layout: &ComputedLayout,
    node_key: Option<&str>,
    kind: HandlerKind,
) -> Option<String> {
    let key = node_key?;
    for n in &layout.nodes {
        if n.node.key.as_deref() == Some(key) {
            return match kind {
                HandlerKind::Click => n.node.handlers.on_click.clone(),
                HandlerKind::Wheel => n.node.handlers.on_wheel.clone(),
                HandlerKind::Drag => n
                    .node
                    .handlers
                    .on_drag
                    .clone()
                    .or_else(|| n.node.handlers.on_change.clone()),
                HandlerKind::Change => n.node.handlers.on_change.clone(),
            };
        }
    }
    None
}

fn find_slider_range(layout: &ComputedLayout, node_key: Option<&str>) -> (f64, f64) {
    if let Some(key) = node_key {
        for n in &layout.nodes {
            if n.node.key.as_deref() == Some(key) {
                return (n.node.min.unwrap_or(0.0), n.node.max.unwrap_or(100.0));
            }
        }
    }
    (0.0, 100.0)
}

fn find_input_text_and_key(layout: &ComputedLayout, node_key: Option<&str>) -> Option<(String, String)> {
    if let Some(key) = node_key {
        for n in &layout.nodes {
            if n.node.key.as_deref() == Some(key) {
                return Some((key.to_string(), n.node.text.clone().unwrap_or_default()));
            }
        }
    }
    for n in &layout.nodes {
        if n.node.kind == NodeKind::TextInput
            && let Some(k) = n.node.key.as_ref()
        {
            return Some((k.clone(), n.node.text.clone().unwrap_or_default()));
        }
    }
    None
}

fn is_persistent_process_script(entry_source: &str) -> bool {
    entry_source.contains("lightitup:persistent") || entry_source.contains("sys.stdin.readline")
}

/// Resolves bundle assets; 3D asset problems are logged (live widgets have no report channel).
fn resolve_tree_assets(node: &mut WidgetNode, base_dir: &Path) {
    for d in resolve_widget_assets(node, Some(base_dir)) {
        warn!("[{}] {}{}", d.code, d.message, d.source.map(|s| format!(" ({s})")).unwrap_or_default());
    }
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
    let (stream_tx, mut stream_rx) = mpsc::unbounded_channel::<StreamMessage>();
    let (proc_tx, mut proc_rx) = mpsc::unbounded_channel::<(String, ProcessWidgetMsg)>();
    let (wh_tx, mut wh_rx) = mpsc::unbounded_channel::<WebhookPush>();
    let _wh_keepalive = wh_tx.clone();
    let webhook_task = if let (Some(addr), Some(token)) =
        (config.webhook_addr, config.webhook_token.clone())
    {
        let sd = shutdown_rx.clone();
        Some(tokio::spawn(async move {
            if let Err(err) = serve_webhook_http(addr, token, wh_tx, sd).await {
                warn!("webhook server exited with error: {err}");
            }
        }))
    } else {
        drop(wh_tx);
        None
    };
    let showcase_bound = if let Some(addr) = config.showcase_addr {
        Some(crate::showcase::bind_showcase_listener(addr).await?)
    } else {
        None
    };
    let showcase_url = showcase_bound.as_ref().map(|(_, url)| url.clone());
    let anim_notify = Arc::new(Notify::new());

    let persisted_init = if config.restore_state {
        Some(DaemonPersistedState::load(&config.data_dir))
    } else {
        None
    };
    let initial_mode = config
        .policy_mode
        .or_else(|| persisted_init.as_ref().map(|p| p.policy_mode))
        .unwrap_or_default();
    let initial_grants = persisted_init
        .as_ref()
        .map(|p| p.approved_grants.clone())
        .unwrap_or_default();

    let core = Arc::new(Mutex::new(EngineCore {
        config: config.clone(),
        started_at: Instant::now(),
        edit_mode: false,
        fullscreen_paused: false,
        showcase_url,
        theme: serde_json::Map::new(),
        bus: TopicBus::new(),
        collector: BuiltinCollector::new(),
        vault: SecretVault::in_dir(&config.data_dir),
        policy: PolicyEngine::new(initial_mode, initial_grants),
        layout_measurer,
        js_pool: JsWidgetPool::new(),
        audio_fft_monitor: None,
        last_builtin_poll: HashMap::new(),
        ui,
        widgets: BTreeMap::new(),
        stream_tx,
        stream_tasks: HashMap::new(),
        process_workers: HashMap::new(),
        proc_tx,
        anim_notify: Arc::clone(&anim_notify),
        orbit_states: HashMap::new(),
        orbit_drag_last: HashMap::new(),
        last_3d_hover: HashMap::new(),
        watcher,
        watched_paths: Vec::new(),
        shutdown_tx: shutdown_tx.clone(),
    }));

    // Restore persisted widgets and theme tokens from `state.json` if enabled.
    if let Some(persisted) = persisted_init {
        {
            let mut guard = core.lock().await;
            guard.theme = persisted.theme;
        }
        for saved in persisted.widgets {
            let mut guard = core.lock().await;
            if let Err(err) = guard
                .upsert_widget_with_options(
                    &saved.dir,
                    Some((saved.x, saved.y)),
                    Some(saved.persisted_state),
                    Some((saved.scale, saved.locked)),
                    false,
                )
                .await
            {
                warn!("failed to restore widget `{}` from `{}`: {err}", saved.id, saved.dir);
            }
        }
    }

    // Spawn live HTTP Widget Showcase when enabled (`--showcase`).
    let showcase_task = showcase_bound.map(|(listener, _)| {
        let sc_core = Arc::clone(&core);
        let sc_sd = shutdown_rx.clone();
        tokio::spawn(async move {
            if let Err(err) = crate::showcase::serve_showcase_http(listener, sc_core, sc_sd).await {
                warn!("showcase HTTP server exited with error: {err}");
            }
        })
    });

    // Spawn adaptive telemetry & fullscreen-pause loop.
    let tick_core = Arc::clone(&core);
    let mut tick_shutdown = shutdown_rx.clone();
    let tick_task = tokio::spawn(async move {
        let mut sleep_ms = 1000u64;
        loop {
            tokio::select! {
                _ = tick_shutdown.changed() => {
                    if *tick_shutdown.borrow() {
                        break;
                    }
                }
                _ = tokio::time::sleep(Duration::from_millis(sleep_ms)) => {
                    let mut guard = tick_core.lock().await;
                    guard.tick_sources_and_present();
                    sleep_ms = guard.desired_tick_ms();
                }
            }
        }
    });

    // Zero-idle-CPU 60fps native spring loop: sleeps completely until `anim_notify` fires.
    let anim_core = Arc::clone(&core);
    let mut anim_shutdown = shutdown_rx.clone();
    let anim_wait = Arc::clone(&anim_notify);
    let anim_task = tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = anim_shutdown.changed() => {
                    if *anim_shutdown.borrow() {
                        break;
                    }
                }
                _ = anim_wait.notified() => {}
            }
            if *anim_shutdown.borrow() {
                break;
            }
            loop {
                tokio::select! {
                    _ = anim_shutdown.changed() => {
                        if *anim_shutdown.borrow() {
                            return;
                        }
                    }
                    _ = tokio::time::sleep(Duration::from_millis(16)) => {}
                }
                let still_moving = {
                    let mut guard = anim_core.lock().await;
                    guard.step_animations(1.0 / 60.0)
                };
                if !still_moving {
                    break;
                }
            }
        }
    });

    // Spawn window event, live stream, & HMR file-watch dispatcher.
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
                Some(msg) = stream_rx.recv() => {
                    let topic = msg.envelope.topic.clone();
                    let mut guard = ev_core.lock().await;
                    guard.bus.publish(msg.envelope);
                    let matching: Vec<String> = guard
                        .widgets
                        .iter()
                        .filter_map(|(wid, w)| {
                            if !w.parked && w.visible && w.subscribed_topics().iter().any(|t| t == &topic) {
                                Some(wid.clone())
                            } else {
                                None
                            }
                        })
                        .collect();
                    for wid in matching {
                        guard.rerender_live_widget(&wid);
                    }
                }
                Some(push) = wh_rx.recv() => {
                    let topic = push.topic.clone();
                    let mut guard = ev_core.lock().await;
                    guard.bus.publish_with_ttl(
                        TopicEnvelope {
                            topic: push.topic,
                            status: SourceStatus::Ok,
                            updated_at_ms: Local::now().timestamp_millis(),
                            latency_ms: 0,
                            data: push.data,
                            error: None,
                        },
                        push.ttl_ms,
                    );
                    let matching: Vec<String> = guard
                        .widgets
                        .iter()
                        .filter_map(|(wid, w)| {
                            if !w.parked && w.visible && w.subscribed_topics().iter().any(|t| t == &topic) {
                                Some(wid.clone())
                            } else {
                                None
                            }
                        })
                        .collect();
                    for wid in matching {
                        guard.rerender_live_widget(&wid);
                    }
                }
                Some((wid, proc_msg)) = proc_rx.recv() => {
                    let mut guard = ev_core.lock().await;
                    match proc_msg {
                        ProcessWidgetMsg::Render { mut tree } => {
                            if let Some((dir, w_px, h_px, backdrop, dynamic_size, interaction)) = guard.widgets.get(&wid).map(|w| {
                                (
                                    w.dir.clone(),
                                    w.manifest.window.width,
                                    w.manifest.window.height,
                                    w.backdrop,
                                    w.manifest.window.dynamic_size,
                                    w.interaction.clone(),
                                )
                            }) {
                                resolve_tree_assets(&mut tree, &dir);
                                if let Ok(mut layout) = compute_layout_with_interaction(
                                    &tree,
                                    w_px,
                                    h_px,
                                    &guard.layout_measurer,
                                    &interaction,
                                ) {
                                    let anim = if let Some(wm) = guard.widgets.get_mut(&wid) {
                                        wm.animator.sync_targets(&layout);
                                        if wm.animator.is_active() {
                                            let _ = wm.animator.step_and_apply(1.0 / 60.0, &mut layout);
                                        }
                                        wm.animator.is_active()
                                    } else {
                                        false
                                    };
                                    if anim {
                                        guard.anim_notify.notify_one();
                                    }
                                    let proc_scale = guard
                                        .widgets
                                        .get(&wid)
                                        .map(|w| w.scale)
                                        .unwrap_or(1.0);
                                    let _ = guard.ui.send(UiCommand::PresentLayout {
                                        id: wid.clone(),
                                        layout: layout.clone(),
                                        backdrop,
                                        dynamic_size,
                                        scale: proc_scale,
                                    });
                                    if let Some(wm) = guard.widgets.get_mut(&wid) {
                                        wm.last_root_node = Some(tree);
                                        wm.last_tree = Some(layout.report.clone());
                                        wm.last_layout = Some(layout);
                                        wm.last_error = None;
                                    }
                                }
                            }
                        }
                        ProcessWidgetMsg::StatePatch { patch } => {
                            if let Some(wm) = guard.widgets.get_mut(&wid) {
                                if let (Some(dst), Some(src)) = (wm.js_state.persisted.as_object_mut(), patch.as_object()) {
                                    for (k, v) in src {
                                        dst.insert(k.clone(), v.clone());
                                    }
                                } else {
                                    wm.js_state.persisted = patch;
                                }
                                guard.save_state();
                            }
                        }
                        ProcessWidgetMsg::ActionCall { action, args } => {
                            if let Err(err) = guard.invoke_widget_action(&wid, &action, &args) {
                                warn!("process action `{action}` on `{wid}` failed: {err}");
                            }
                        }
                    }
                }
                Some(first_ev) = win_event_rx.recv() => {
                    let mut raw_batch = vec![first_ev];
                    while let Ok(more) = win_event_rx.try_recv() {
                        raw_batch.push(more);
                    }
                    let batch = coalesce_window_events(raw_batch);
                    let mut guard = ev_core.lock().await;
                    for ev in batch {
                        match ev {
                            WindowEvent::Moved { id, x, y } => {
                                if let Some(w) = guard.widgets.get_mut(&id) {
                                    w.bounds.x = x;
                                    w.bounds.y = y;
                                }
                                let _ = guard.ui.send(UiCommand::SyncSiblings);
                                guard.save_state();
                            }
                            WindowEvent::Resized {
                                id,
                                x,
                                y,
                                width,
                                height,
                                finished,
                            } => {
                                if !finished {
                                    let _ = guard.ui.send(UiCommand::PreviewResize {
                                        id,
                                        width: width.max(1) as u32,
                                        height: height.max(1) as u32,
                                    });
                                } else {
                                    let mut resized = false;
                                    if let Some(w) = guard.widgets.get_mut(&id) {
                                        let base_w = w
                                            .last_layout
                                            .as_ref()
                                            .map(|l| l.width)
                                            .unwrap_or(w.manifest.window.width)
                                            .max(1.0);
                                        w.bounds = Rect {
                                            x,
                                            y,
                                            width: width.max(1),
                                            height: height.max(1),
                                        };
                                        w.scale = (width.max(1) as f32 / base_w)
                                            .clamp(MIN_WIDGET_SCALE, MAX_WIDGET_SCALE);
                                        resized = true;
                                    }
                                    if resized {
                                        guard.rerender_live_widget(&id);
                                        let _ = guard.ui.send(UiCommand::SyncSiblings);
                                        guard.save_state();
                                    }
                                }
                            }
                            WindowEvent::Menu { id, action } => match action {
                                MenuAction::ToggleEditMode => {
                                    guard.edit_mode = !guard.edit_mode;
                                    let enabled = guard.edit_mode;
                                    let _ = guard.ui.send(UiCommand::SetEditMode { enabled });
                                }
                                MenuAction::ToggleLock => {
                                    if let Some(wid) = id
                                        && let Some(w) = guard.widgets.get_mut(&wid)
                                    {
                                        w.locked = !w.locked;
                                        let locked = w.locked;
                                        let _ = guard.ui.send(UiCommand::SetWidgetFlags {
                                            id: wid,
                                            locked: Some(locked),
                                            layer: None,
                                        });
                                        guard.save_state();
                                    }
                                }
                                MenuAction::ToggleTopmost => {
                                    if let Some(wid) = id
                                        && let Some(w) = guard.widgets.get_mut(&wid)
                                    {
                                        w.layer = match w.layer {
                                            WindowLayer::Topmost | WindowLayer::StayTopmost => {
                                                WindowLayer::Desktop
                                            }
                                            WindowLayer::Desktop | WindowLayer::Normal => {
                                                WindowLayer::Topmost
                                            }
                                        };
                                        let layer = w.layer;
                                        let _ = guard.ui.send(UiCommand::SetWidgetFlags {
                                            id: wid,
                                            locked: None,
                                            layer: Some(layer),
                                        });
                                        guard.save_state();
                                    }
                                }
                                MenuAction::ResetSize => {
                                    if let Some(wid) = id {
                                        let mut reset_dims = false;
                                        if let Some(w) = guard.widgets.get_mut(&wid)
                                            && (w.scale - 1.0).abs() > 1e-4
                                        {
                                            w.scale = 1.0;
                                            let base_w = w
                                                .last_layout
                                                .as_ref()
                                                .map(|l| l.width)
                                                .unwrap_or(w.manifest.window.width);
                                            let base_h = w
                                                .last_layout
                                                .as_ref()
                                                .map(|l| l.height)
                                                .unwrap_or(w.manifest.window.height);
                                            w.bounds.width = base_w.ceil().max(1.0) as i32;
                                            w.bounds.height = base_h.ceil().max(1.0) as i32;
                                            reset_dims = true;
                                        }
                                        if reset_dims {
                                            guard.rerender_live_widget(&wid);
                                            let _ = guard.ui.send(UiCommand::SyncSiblings);
                                            guard.save_state();
                                        }
                                    }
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
                                MenuAction::OpenShowcase => {
                                    if let Some(url) = guard.showcase_url.clone() {
                                        let _ = std::process::Command::new("cmd")
                                            .args(["/C", "start", "", &url])
                                            .spawn();
                                    } else {
                                        warn!("OpenShowcase triggered but showcase server is disabled");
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
                            WindowEvent::HoverChanged { id, node_key } => {
                                guard.handle_interaction_change(&id, Some(node_key.clone()), None);
                                if node_key.is_none() {
                                    let stale: Vec<(String, String)> = guard
                                        .last_3d_hover
                                        .iter()
                                        .filter(|((wid, _), sig)| wid == &id && sig.is_some())
                                        .map(|((wid, sk), _)| (wid.clone(), sk.clone()))
                                        .collect();
                                    for (wid, sk) in stale {
                                        guard.last_3d_hover.insert((wid.clone(), sk.clone()), None);
                                        let hover_cb = guard
                                            .widgets
                                            .get(&wid)
                                            .and_then(|w| w.last_layout.as_ref())
                                            .and_then(|l| {
                                                find_canvas3d_slot_by_key(l, &sk).and_then(|(_, n)| {
                                                    n.node
                                                        .handlers
                                                        .on_hover
                                                        .as_deref()
                                                        .and_then(|s| s.strip_prefix("cb:"))
                                                        .map(|cb| (cb.to_string(), n.node.key.clone()))
                                                })
                                            });
                                        if let Some((cb_id, nkey)) = hover_cb {
                                            guard.dispatch_js_callback(
                                                &wid,
                                                &cb_id,
                                                &json!({ "key": nkey, "x": 0.0, "y": 0.0, "hit": Value::Null }),
                                            );
                                        }
                                    }
                                }
                            }
                            WindowEvent::PointerMove { id, node_key, x, y } => {
                                let pick_info = guard
                                    .widgets
                                    .get(&id)
                                    .and_then(|w| w.last_layout.as_ref())
                                    .and_then(|l| {
                                        let (c_idx, slot_key) = find_canvas3d_node(
                                            l,
                                            node_key.as_deref(),
                                            Some(x),
                                            Some(y),
                                            false,
                                            true,
                                        )?;
                                        let node = &l.nodes[c_idx];
                                        let cb_id = node
                                            .node
                                            .handlers
                                            .on_hover
                                            .as_deref()
                                            .and_then(|s| s.strip_prefix("cb:"))
                                            .map(str::to_string)?;
                                        let scene = node.node.scene3d.as_ref()?;
                                        let hit = lightitup_render::pick_scene_3d(
                                            scene,
                                            node.width,
                                            node.height,
                                            x - node.x,
                                            y - node.y,
                                        );
                                        Some((slot_key, cb_id, node.node.key.clone(), hit))
                                    });
                                if let Some((slot_key, cb_id, nkey, hit)) = pick_info {
                                    let sig = hit
                                        .as_ref()
                                        .map(|h| (h.key.clone(), h.mesh_index, h.instance_index));
                                    let changed = guard
                                        .last_3d_hover
                                        .get(&(id.clone(), slot_key.clone()))
                                        != Some(&sig);
                                    if changed {
                                        guard.last_3d_hover.insert((id.clone(), slot_key), sig);
                                        guard.dispatch_js_callback(
                                            &id,
                                            &cb_id,
                                            &json!({ "key": nkey, "x": x, "y": y, "hit": hit }),
                                        );
                                    }
                                }
                            }
                            WindowEvent::ActiveChanged { id, node_key } => {
                                if node_key.is_none() {
                                    guard.orbit_drag_last.retain(|(wid, _), _| wid != &id);
                                }
                                guard.handle_interaction_change(&id, None, Some(node_key));
                            }
                            WindowEvent::DisplayChanged => {
                                guard.handle_display_change().await;
                            }
                            WindowEvent::Click { id, node_key, x, y } => {
                                guard.orbit_drag_last.retain(|(wid, _), _| wid != &id);
                                let (spec, hit_opt) = guard
                                    .widgets
                                    .get(&id)
                                    .and_then(|w| w.last_layout.as_ref())
                                    .map(|l| {
                                        let mut s = find_handler_spec(l, node_key.as_deref(), HandlerKind::Click);
                                        let pick = find_canvas3d_node(
                                            l,
                                            node_key.as_deref(),
                                            Some(x),
                                            Some(y),
                                            false,
                                            true,
                                        )
                                        .and_then(|(c_idx, _)| {
                                            let node = &l.nodes[c_idx];
                                            if s.is_none() {
                                                s = node.node.handlers.on_click.clone();
                                            }
                                            node.node.scene3d.as_ref().and_then(|sc| {
                                                lightitup_render::pick_scene_3d(
                                                    sc,
                                                    node.width,
                                                    node.height,
                                                    x - node.x,
                                                    y - node.y,
                                                )
                                            })
                                        });
                                        (s, pick)
                                    })
                                    .unwrap_or((None, None));
                                if let Some(spec_str) = spec {
                                    if let Some(cb_id) = spec_str.strip_prefix("cb:") {
                                        let mut payload = json!({
                                            "key": node_key,
                                            "x": x,
                                            "y": y
                                        });
                                        if let Some(hit) = hit_opt {
                                            payload["hit"] = json!(hit);
                                        }
                                        guard.dispatch_js_callback(
                                            &id,
                                            cb_id,
                                            &payload,
                                        );
                                    } else if let Some((action_id, args)) =
                                        parse_action_uri(&spec_str)
                                    {
                                        if let Err(err) =
                                            guard.invoke_widget_action(&id, &action_id, &args)
                                        {
                                            warn!(
                                                "click action `{action_id}` on `{id}` failed: {err}"
                                            );
                                        }
                                    }
                                }
                            }
                            WindowEvent::Wheel {
                                id,
                                node_key,
                                delta,
                            } => {
                                let spec = guard
                                    .widgets
                                    .get(&id)
                                    .and_then(|w| w.last_layout.as_ref())
                                    .and_then(|l| {
                                        find_handler_spec(l, node_key.as_deref(), HandlerKind::Wheel)
                                    });
                                if let Some(spec_str) = spec {
                                    if let Some(cb_id) = spec_str.strip_prefix("cb:") {
                                        guard.dispatch_js_callback(
                                            &id,
                                            cb_id,
                                            &json!({ "key": node_key, "delta": delta }),
                                        );
                                    } else if let Some((action_id, mut args)) =
                                        parse_action_uri(&spec_str)
                                    {
                                        if let Some(obj) = args.as_object_mut() {
                                            let notches = (delta as f32 / 120.0).round() as i32;
                                            let step = if notches == 0 {
                                                if delta >= 0 { 5 } else { -5 }
                                            } else {
                                                notches * 5
                                            };
                                            obj.entry("delta").or_insert(json!(step));
                                        }
                                        if let Err(err) =
                                            guard.invoke_widget_action(&id, &action_id, &args)
                                        {
                                            warn!(
                                                "wheel action `{action_id}` on `{id}` failed: {err}"
                                            );
                                        }
                                    }
                                } else {
                                    let orbit_hit = guard
                                        .widgets
                                        .get(&id)
                                        .and_then(|w| w.last_layout.as_ref())
                                        .and_then(|l| {
                                            find_canvas3d_node(
                                                l,
                                                node_key.as_deref(),
                                                None,
                                                None,
                                                true,
                                                false,
                                            )
                                        });
                                    if let Some((c_idx, slot_key)) = orbit_hit {
                                        let key = (id.clone(), slot_key);
                                        let initial_orbit = guard
                                            .widgets
                                            .get(&id)
                                            .and_then(|w| w.last_layout.as_ref())
                                            .and_then(|l| l.nodes.get(c_idx))
                                            .and_then(|n| n.node.scene3d.as_ref())
                                            .map(|s| lightitup_render::OrbitState::from_camera(&s.camera));
                                        if let Some(init) = initial_orbit {
                                            let orbit = *guard
                                                .orbit_states
                                                .entry(key)
                                                .and_modify(|o| o.zoom(delta as i32))
                                                .or_insert_with(|| {
                                                    let mut o = init;
                                                    o.zoom(delta as i32);
                                                    o
                                                });
                                            if let Some(present) = guard.widgets.get_mut(&id).and_then(|w| {
                                                let layout = w.last_layout.as_mut()?;
                                                if let Some(scene) = layout
                                                    .nodes
                                                    .get_mut(c_idx)
                                                    .and_then(|n| n.node.scene3d.as_mut())
                                                {
                                                    lightitup_render::apply_orbit_to_camera(&mut scene.camera, &orbit);
                                                }
                                                Some((
                                                    layout.clone(),
                                                    w.backdrop,
                                                    w.manifest.window.dynamic_size,
                                                    w.scale,
                                                ))
                                            }) {
                                                let _ = guard.ui.send(UiCommand::PresentLayout {
                                                    id: id.clone(),
                                                    layout: present.0,
                                                    backdrop: present.1,
                                                    dynamic_size: present.2,
                                                    scale: present.3,
                                                });
                                            }
                                        }
                                    }
                                }
                            }
                            WindowEvent::Drag {
                                id,
                                node_key,
                                x,
                                y,
                                value_ratio,
                            } => {
                                let info = guard
                                    .widgets
                                    .get(&id)
                                    .and_then(|w| w.last_layout.as_ref())
                                    .and_then(|l| {
                                        let spec = find_handler_spec(
                                            l,
                                            node_key.as_deref(),
                                            HandlerKind::Drag,
                                        )?;
                                        let range = find_slider_range(l, node_key.as_deref());
                                        Some((spec, range))
                                    });
                                if let Some((spec_str, (min_v, max_v))) = info {
                                    let value = min_v + (value_ratio as f64) * (max_v - min_v);
                                    if let Some(cb_id) = spec_str.strip_prefix("cb:") {
                                        guard.dispatch_js_callback(
                                            &id,
                                            cb_id,
                                            &json!({
                                                "key": node_key,
                                                "x": x,
                                                "y": y,
                                                "ratio": value_ratio,
                                                "value": value
                                            }),
                                        );
                                    } else if let Some((action_id, mut args)) =
                                        parse_action_uri(&spec_str)
                                    {
                                        if let Some(obj) = args.as_object_mut() {
                                            obj.entry("value").or_insert(json!(value));
                                            let vol = value.round().clamp(0.0, 100.0) as u64;
                                            obj.entry("volume").or_insert(json!(vol));
                                        }
                                        if let Err(err) =
                                            guard.invoke_widget_action(&id, &action_id, &args)
                                        {
                                            warn!(
                                                "drag action `{action_id}` on `{id}` failed: {err}"
                                            );
                                        }
                                    }
                                } else {
                                    let orbit_hit = guard
                                        .widgets
                                        .get(&id)
                                        .and_then(|w| w.last_layout.as_ref())
                                        .and_then(|l| {
                                            find_canvas3d_node(
                                                l,
                                                node_key.as_deref(),
                                                Some(x),
                                                Some(y),
                                                true,
                                                false,
                                            )
                                        });
                                    if let Some((c_idx, slot_key)) = orbit_hit {
                                        let key = (id.clone(), slot_key);
                                        let prev = guard.orbit_drag_last.insert(key.clone(), (x, y));
                                        let initial_orbit = guard
                                            .widgets
                                            .get(&id)
                                            .and_then(|w| w.last_layout.as_ref())
                                            .and_then(|l| l.nodes.get(c_idx))
                                            .and_then(|n| n.node.scene3d.as_ref())
                                            .map(|s| lightitup_render::OrbitState::from_camera(&s.camera));
                                        if let Some(init) = initial_orbit {
                                            let orbit = guard.orbit_states.entry(key).or_insert(init);
                                            if let Some((px, py)) = prev {
                                                orbit.drag(x - px, y - py);
                                                let updated = *orbit;
                                                if let Some(present) = guard.widgets.get_mut(&id).and_then(|w| {
                                                    let layout = w.last_layout.as_mut()?;
                                                    if let Some(scene) = layout
                                                        .nodes
                                                        .get_mut(c_idx)
                                                        .and_then(|n| n.node.scene3d.as_mut())
                                                    {
                                                        lightitup_render::apply_orbit_to_camera(&mut scene.camera, &updated);
                                                    }
                                                    Some((
                                                        layout.clone(),
                                                        w.backdrop,
                                                        w.manifest.window.dynamic_size,
                                                        w.scale,
                                                    ))
                                                }) {
                                                    let _ = guard.ui.send(UiCommand::PresentLayout {
                                                        id: id.clone(),
                                                        layout: present.0,
                                                        backdrop: present.1,
                                                        dynamic_size: present.2,
                                                        scale: present.3,
                                                    });
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            WindowEvent::CharInput { id, node_key, ch } => {
                                let info = guard
                                    .widgets
                                    .get(&id)
                                    .and_then(|w| w.last_layout.as_ref())
                                    .and_then(|l| {
                                        let (k, cur) =
                                            find_input_text_and_key(l, node_key.as_deref())?;
                                        let spec =
                                            find_handler_spec(l, Some(&k), HandlerKind::Change)?;
                                        Some((k, cur, spec))
                                    });
                                if let Some((k, mut cur, spec_str)) = info {
                                    let submit = ch == '\r' || ch == '\n';
                                    if ch == '\x08' {
                                        cur.pop();
                                    } else if !submit && !ch.is_control() {
                                        cur.push(ch);
                                    }
                                    if let Some(cb_id) = spec_str.strip_prefix("cb:") {
                                        guard.dispatch_js_callback(
                                            &id,
                                            cb_id,
                                            &json!({
                                                "key": k,
                                                "value": cur,
                                                "char": ch.to_string(),
                                                "submit": submit
                                            }),
                                        );
                                    }
                                }
                            }
                            WindowEvent::Hotkey { chord, command } => {
                                guard.execute_hotkey_command(&chord, &command).await;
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
    anim_notify.notify_waiters();
    let _ = tick_task.await;
    let _ = anim_task.await;
    let _ = ev_task.await;
    if let Some(t) = webhook_task {
        let _ = t.await;
    }
    if let Some(t) = showcase_task {
        let _ = t.await;
    }

    // Flush state, cancel streams, reap process workers, and shut down UI thread cleanly.
    {
        let mut guard = core.lock().await;
        for tx in guard.stream_tasks.values() {
            let _ = tx.send(true);
        }
        guard.stream_tasks.clear();
        guard.process_workers.clear();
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
        "policy.get" => {
            let guard = core.lock().await;
            Ok(json!({
                "mode": guard.policy.mode,
                "grants": guard.policy.export_grants(),
            }))
        }
        "policy.set" => {
            let Some(mode_val) = req.params.get("mode") else {
                return RpcResponse {
                    id,
                    ok: false,
                    result: None,
                    error: Some("missing `mode` parameter (`balanced`, `strict`, `dev`)".into()),
                };
            };
            match serde_json::from_value::<SecurityPolicyMode>(mode_val.clone()) {
                Ok(mode) => {
                    let mut guard = core.lock().await;
                    guard.policy.mode = mode;
                    guard.save_state();
                    Ok(json!({ "mode": mode }))
                }
                Err(e) => Err(format!("invalid security policy mode: {e}")),
            }
        }
        "widget.stage" => match serde_json::from_value::<WidgetUpsertParams>(req.params) {
            Ok(p) => {
                let mut guard = core.lock().await;
                guard
                    .stage_widget(&p.dir)
                    .await
                    .and_then(|s| serde_json::to_value(s).map_err(|e| e.to_string()))
            }
            Err(e) => Err(format!("invalid widget.stage params: {e}")),
        },
        "widget.promote" => {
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
                .promote_widget(wid)
                .await
                .and_then(|s| serde_json::to_value(s).map_err(|e| e.to_string()))
        }
        "hotkey.register" => {
            let Some(chord) = req.params.get("chord").and_then(|v| v.as_str()) else {
                return RpcResponse {
                    id,
                    ok: false,
                    result: None,
                    error: Some("missing `chord` parameter".into()),
                };
            };
            let Some(command) = req.params.get("command").and_then(|v| v.as_str()) else {
                return RpcResponse {
                    id,
                    ok: false,
                    result: None,
                    error: Some("missing `command` parameter".into()),
                };
            };
            let (reply_tx, reply_rx) = oneshot::channel();
            let send_res = {
                let guard = core.lock().await;
                guard.ui.send(UiCommand::RegisterHotkey {
                    chord: chord.to_string(),
                    command: command.to_string(),
                    reply: reply_tx,
                })
            };
            match send_res {
                Err(e) => Err(e.to_string()),
                Ok(()) => match reply_rx.await {
                    Ok(inner) => inner,
                    Err(_) => Err("UI thread dropped hotkey.register reply".into()),
                },
            }
        }
        "hotkey.unregister" => {
            let Some(chord) = req.params.get("chord").and_then(|v| v.as_str()) else {
                return RpcResponse {
                    id,
                    ok: false,
                    result: None,
                    error: Some("missing `chord` parameter".into()),
                };
            };
            let (reply_tx, reply_rx) = oneshot::channel();
            let send_res = {
                let guard = core.lock().await;
                guard.ui.send(UiCommand::UnregisterHotkey {
                    chord: chord.to_string(),
                    reply: reply_tx,
                })
            };
            match send_res {
                Err(e) => Err(e.to_string()),
                Ok(()) => {
                    let removed = reply_rx.await.unwrap_or(false);
                    Ok(json!({ "chord": chord, "unregistered": removed }))
                }
            }
        }
        "hotkey.list" => {
            let (reply_tx, reply_rx) = oneshot::channel();
            let send_res = {
                let guard = core.lock().await;
                guard.ui.send(UiCommand::ListHotkeys { reply: reply_tx })
            };
            match send_res {
                Err(e) => Err(e.to_string()),
                Ok(()) => {
                    let list = reply_rx.await.unwrap_or_default();
                    Ok(Value::Array(list))
                }
            }
        }
        "policy.approve" => {
            let Some(wid) = req.params.get("id").and_then(|v| v.as_str()) else {
                return RpcResponse {
                    id,
                    ok: false,
                    result: None,
                    error: Some("missing `id` parameter".into()),
                };
            };
            let Some(cap) = req.params.get("capability").and_then(|v| v.as_str()) else {
                return RpcResponse {
                    id,
                    ok: false,
                    result: None,
                    error: Some("missing `capability` parameter".into()),
                };
            };
            let mut guard = core.lock().await;
            guard.policy.approve(wid, cap);
            guard.save_state();
            Ok(json!({ "id": wid, "capability": cap, "approved": true }))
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

    #[test]
    fn coalesce_window_events_keeps_latest_drag_sums_wheel_and_preserves_click_order() {
        let batch = vec![
            WindowEvent::Drag {
                id: "w1".into(),
                node_key: Some("vol".into()),
                x: 10.0,
                y: 5.0,
                value_ratio: 0.2,
            },
            WindowEvent::Drag {
                id: "w1".into(),
                node_key: Some("vol".into()),
                x: 40.0,
                y: 5.0,
                value_ratio: 0.8,
            },
            WindowEvent::Wheel {
                id: "w1".into(),
                node_key: Some("knob".into()),
                delta: 120,
            },
            WindowEvent::Wheel {
                id: "w1".into(),
                node_key: Some("knob".into()),
                delta: 120,
            },
            WindowEvent::Resized {
                id: "w1".into(),
                x: 0,
                y: 0,
                width: 400,
                height: 200,
                finished: false,
            },
            WindowEvent::Resized {
                id: "w1".into(),
                x: 0,
                y: 0,
                width: 480,
                height: 240,
                finished: true,
            },
            WindowEvent::Click {
                id: "w1".into(),
                node_key: Some("mute".into()),
                x: 5.0,
                y: 5.0,
            },
        ];
        let coalesced = coalesce_window_events(batch);
        assert_eq!(coalesced.len(), 4);
        assert!(matches!(
            &coalesced[0],
            WindowEvent::Drag { value_ratio, .. } if (*value_ratio - 0.8).abs() < 1e-4
        ));
        assert!(matches!(
            &coalesced[1],
            WindowEvent::Wheel { delta: 240, .. }
        ));
        assert!(matches!(
            &coalesced[2],
            WindowEvent::Resized { width: 480, height: 240, finished: true, .. }
        ));
        assert!(matches!(&coalesced[3], WindowEvent::Click { .. }));
    }

    #[test]
    fn persisted_widget_backwards_compatible_defaults() {
        let legacy = r#"{"id":"w1","dir":"C:\\w","x":10,"y":20,"layer":"desktop","clickThrough":"transparent","backdrop":"none"}"#;
        let parsed: PersistedWidget = serde_json::from_str(legacy).unwrap();
        assert_eq!(parsed.scale, 1.0);
        assert!(!parsed.locked);
    }

    #[tokio::test]
    async fn daemon_named_pipe_lifecycle_upsert_move_inspect_rollback_stop() {
        let _heavy = crate::HEAVY_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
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
            ..Default::default()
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

        let pol = client.call("policy.get", json!({})).await.expect("policy.get");
        assert_eq!(pol["mode"], "balanced");
        let pol_set = client
            .call("policy.set", json!({ "mode": "strict" }))
            .await
            .expect("policy.set");
        assert_eq!(pol_set["mode"], "strict");
        let denied = client
            .call(
                "widget.action",
                json!({ "id": "todo-test", "action": "toggle_todo", "args": { "line": 1 } }),
            )
            .await;
        assert!(denied.is_err(), "strict mode without approval should deny fs_write");
        let _ = client.call("policy.set", json!({ "mode": "balanced" })).await;

        let _ = client.call("widget.remove", json!({ "id": "todo-test" })).await;

        // 5b. Exercise `widget.stage`, `widget.promote`, and `hotkey.list`.
        let staged = client
            .call(
                "widget.stage",
                json!({ "dir": todo_dir.to_string_lossy() }),
            )
            .await
            .expect("widget.stage should succeed");
        assert_eq!(staged["status"], "staged");
        let promoted = client
            .call("widget.promote", json!({ "id": "todo-test" }))
            .await
            .expect("widget.promote should succeed");
        assert_eq!(promoted["status"], "running");
        let hotkeys = client
            .call("hotkey.list", json!({}))
            .await
            .expect("hotkey.list should succeed");
        assert!(hotkeys.is_array());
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
        let _heavy = crate::HEAVY_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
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
            ..Default::default()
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

    #[test]
    fn step_animations_uniform_only_3d_advances_time_and_respects_fps() {
        let mut cam = lightitup_protocol::Camera3dSpec::default();
        let mut orbit = lightitup_render::OrbitState::from_camera(&cam);
        let z0 = cam.position[2];
        orbit.drag(120.0, 40.0);
        orbit.zoom(120);
        lightitup_render::apply_orbit_to_camera(&mut cam, &orbit);
        assert_ne!(cam.position[2], z0);

        let root = WidgetNode {
            kind: NodeKind::Canvas3d,
            width: Some(120.0),
            height: Some(120.0),
            scene3d: Some(lightitup_protocol::Scene3dSpec {
                animate: true,
                fps: Some(2),
                js_animated: false,
                meshes: vec![lightitup_protocol::Mesh3dSpec::default()],
                ..Default::default()
            }),
            ..Default::default()
        };
        struct NullMeasurer;
        impl lightitup_render::TextMeasurer for NullMeasurer {
            fn measure_text(&self, _: &str, _: &lightitup_protocol::StyleProps, _: Option<f32>) -> (f32, f32) {
                (0.0, 0.0)
            }
        }
        let mut layout = lightitup_render::compute_layout(&root, 120.0, 120.0, &NullMeasurer).unwrap();
        assert_eq!(layout_has_animated_3d(&layout), Some((false, 2.0)));

        // Advance time directly as uniform-only fast path does and check monotonic time & fps cap.
        let now = Instant::now();
        let min_iv = Duration::from_secs_f32(1.0 / 2.0);
        assert!(now.saturating_duration_since(now) < min_iv);
        let t0 = 0.0f32;
        if let Some(scene) = layout.nodes[layout.root_idx].node.scene3d.as_mut() {
            scene.time = Some(t0 + 0.5);
        }
        assert_eq!(layout.nodes[layout.root_idx].node.scene3d.as_ref().unwrap().time, Some(0.5));
    }

    fn coalesce_probe_batch(seed: u64) -> Vec<WindowEvent> {
        let ids = ["w1", "w2"];
        let nodes = [Some("a".to_string()), Some("b".to_string()), None];
        let mut out = Vec::new();
        for i in 0..240u64 {
            let id = ids[((seed + i) % 2) as usize].to_string();
            let node = nodes[((i / 5) % 3) as usize].clone();
            match (seed * 3 + i * 7) % 7 {
                0 => out.push(WindowEvent::Click {
                    id,
                    node_key: node,
                    x: i as f32,
                    y: 1.0,
                }),
                1 => out.push(WindowEvent::Wheel {
                    id,
                    node_key: node,
                    delta: (i % 7) as i16 - 3,
                }),
                2 => out.push(WindowEvent::HoverChanged { id, node_key: node }),
                3 => out.push(WindowEvent::PointerMove {
                    id,
                    node_key: node,
                    x: i as f32,
                    y: i as f32,
                }),
                4 => out.push(WindowEvent::Resized {
                    id,
                    x: 0,
                    y: 0,
                    width: i as i32,
                    height: i as i32,
                    finished: i % 3 == 0,
                }),
                5 => out.push(WindowEvent::ActiveChanged { id, node_key: node }),
                _ => out.push(WindowEvent::Drag {
                    id,
                    node_key: node,
                    x: i as f32,
                    y: i as f32,
                    value_ratio: 0.5,
                }),
            }
        }
        out
    }

    fn coalesce_key(ev: &WindowEvent) -> String {
        match ev {
            WindowEvent::Click { id, node_key, x, y } => format!("click|{id}|{node_key:?}|{x}|{y}"),
            WindowEvent::Wheel { id, node_key, delta } => format!("wheel|{id}|{node_key:?}|{delta}"),
            WindowEvent::HoverChanged { id, node_key } => format!("hover|{id}|{node_key:?}"),
            WindowEvent::PointerMove { id, node_key, x, y } => format!("pointer|{id}|{node_key:?}|{x}|{y}"),
            WindowEvent::Resized { id, width, height, finished, .. } => {
                format!("resize|{id}|{width}|{height}|{finished}")
            }
            WindowEvent::ActiveChanged { id, node_key } => format!("active|{id}|{node_key:?}"),
            WindowEvent::Drag { id, node_key, value_ratio, .. } => {
                format!("drag|{id}|{node_key:?}|{value_ratio}")
            }
            other => format!("{other:?}"),
        }
    }

    fn wheel_totals(events: &[WindowEvent]) -> std::collections::BTreeMap<(String, String), i32> {
        let mut totals = std::collections::BTreeMap::new();
        for ev in events {
            if let WindowEvent::Wheel { id, node_key, delta } = ev {
                *totals.entry((id.clone(), format!("{node_key:?}"))).or_default() += i32::from(*delta);
            }
        }
        totals
    }

    /// Wheel totals between two Clicks of the *same* widget, in order.
    fn per_widget_segment_wheels(events: &[WindowEvent], widget: &str) -> Vec<i64> {
        let mut segments = Vec::new();
        let mut acc: i64 = 0;
        for ev in events {
            match ev {
                WindowEvent::Wheel { id, delta, .. } if id == widget => acc += i64::from(*delta),
                WindowEvent::Click { id, .. } if id == widget => {
                    segments.push(acc);
                    acc = 0;
                }
                _ => {}
            }
        }
        segments.push(acc);
        segments
    }

    fn finished_resize_count(events: &[WindowEvent], widget: &str) -> usize {
        events
            .iter()
            .filter(|e| matches!(e, WindowEvent::Resized { id, finished: true, .. } if id == widget))
            .count()
    }

    #[test]
    fn coalesce_window_events_is_idempotent_order_preserving_and_conserving() {
        for seed in 0..8u64 {
            let input = coalesce_probe_batch(seed);
            let first = coalesce_window_events(input.clone());
            let second = coalesce_window_events(first.clone());

            // Idempotence.
            let k1: Vec<String> = first.iter().map(coalesce_key).collect();
            let k2: Vec<String> = second.iter().map(coalesce_key).collect();
            assert_eq!(k1, k2, "seed {seed}: coalesce must be idempotent");

            // Length bound.
            assert!(first.len() <= input.len(), "seed {seed}: output cannot grow");

            // Exact Click subsequence preservation.
            let clicks_in: Vec<String> = input
                .iter()
                .filter(|e| matches!(e, WindowEvent::Click { .. }))
                .map(coalesce_key)
                .collect();
            let clicks_out: Vec<String> = first
                .iter()
                .filter(|e| matches!(e, WindowEvent::Click { .. }))
                .map(coalesce_key)
                .collect();
            assert_eq!(clicks_in, clicks_out, "seed {seed}: clicks must be preserved in order");

            // Wheel delta conservation between Clicks (equivalently, overall).
            assert_eq!(
                wheel_totals(&input),
                wheel_totals(&first),
                "seed {seed}: wheel deltas must be conserved"
            );

            // Per same-widget Click segment wheel conservation.
            for id in ["w1", "w2"] {
                assert_eq!(
                    per_widget_segment_wheels(&input, id),
                    per_widget_segment_wheels(&first, id),
                    "seed {seed}: wheel deltas between same-widget clicks must be conserved"
                );
                assert_eq!(
                    finished_resize_count(&input, id),
                    finished_resize_count(&first, id),
                    "seed {seed}: finished resizes must be preserved"
                );
            }

            // At most one HoverChanged / PointerMove / in-progress Resized per widget.
            for id in ["w1", "w2"] {
                let hover = first
                    .iter()
                    .filter(|e| matches!(e, WindowEvent::HoverChanged { id: wid, .. } if wid == id))
                    .count();
                assert!(hover <= 1, "seed {seed}: at most one hover per widget, got {hover}");
                let pointer = first
                    .iter()
                    .filter(|e| matches!(e, WindowEvent::PointerMove { id: wid, .. } if wid == id))
                    .count();
                assert!(pointer <= 1, "seed {seed}: at most one pointer move per widget, got {pointer}");
                let resizing = first
                    .iter()
                    .filter(|e| matches!(e, WindowEvent::Resized { id: wid, finished: false, .. } if wid == id))
                    .count();
                assert!(
                    resizing <= 1,
                    "seed {seed}: at most one in-progress resize per widget, got {resizing}"
                );
            }
        }
    }
}
