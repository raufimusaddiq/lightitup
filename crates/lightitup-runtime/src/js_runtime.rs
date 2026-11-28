use std::collections::{BTreeMap, HashMap};
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use lightitup_protocol::{Frame3dInfo, WidgetNode};
use rquickjs::context::EvalOptions;
use rquickjs::{CatchResultExt, Context, Runtime};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{RuntimeError, transpile_tsx};

const PRELUDE_JS: &str = include_str!("prelude.js");

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct JsWidgetState {
    pub ephemeral: Value,
    pub persisted: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueuedAction {
    pub action: String,
    #[serde(default)]
    pub args: Value,
}

#[derive(Debug, Clone)]
pub struct JsRenderConfig {
    pub entry_name: String,
    pub timeout_ms: u64,
    pub memory_limit_bytes: usize,
}

impl Default for JsRenderConfig {
    fn default() -> Self {
        Self {
            entry_name: "src/widget.tsx".to_string(),
            timeout_ms: 100,
            memory_limit_bytes: 16 * 1024 * 1024,
        }
    }
}

#[derive(Debug, Clone)]
pub struct JsRenderOutput {
    pub tree: WidgetNode,
    pub console_logs: Vec<String>,
    pub js_memory_bytes: usize,
    pub eval_ms: f64,
    pub state: JsWidgetState,
    pub queued_actions: Vec<QueuedAction>,
}

struct RuntimeGuard<'a>(&'a Runtime);

impl Drop for RuntimeGuard<'_> {
    fn drop(&mut self) {
        self.0.set_interrupt_handler(None);
        self.0.run_gc();
    }
}

struct PassInterruptGuard<'a>(&'a Runtime);

impl Drop for PassInterruptGuard<'_> {
    fn drop(&mut self) {
        self.0.set_interrupt_handler(None);
    }
}

/// Executes a TSX/JSX/JS widget by first transpiling with `oxc` then running in QuickJS-NG.
pub fn render_js_widget(
    source_code: &str,
    sources: &BTreeMap<String, Value>,
    theme: &Value,
    widget_config: &Value,
    cfg: &JsRenderConfig,
) -> Result<JsRenderOutput, RuntimeError> {
    render_js_widget_with_frame(source_code, sources, theme, widget_config, None, cfg)
}

/// Executes a TSX/JSX/JS widget with an explicit 3D animation `Frame3dInfo` tick.
pub fn render_js_widget_with_frame(
    source_code: &str,
    sources: &BTreeMap<String, Value>,
    theme: &Value,
    widget_config: &Value,
    frame: Option<Frame3dInfo>,
    cfg: &JsRenderConfig,
) -> Result<JsRenderOutput, RuntimeError> {
    let transpiled = transpile_tsx(source_code, &cfg.entry_name)?;
    eval_js_inner(
        &transpiled,
        sources,
        theme,
        widget_config,
        &JsWidgetState::default(),
        None,
        frame,
        cfg,
    )
}

/// Executes pre-transpiled ES2020 JavaScript inside a confined QuickJS-NG VM with memory & CPU
/// limits and explicit `run_gc()` cleanup on every exit path.
pub fn render_pretranspiled_js_widget(
    transpiled: &str,
    sources: &BTreeMap<String, Value>,
    theme: &Value,
    widget_config: &Value,
    cfg: &JsRenderConfig,
) -> Result<JsRenderOutput, RuntimeError> {
    eval_js_inner(
        transpiled,
        sources,
        theme,
        widget_config,
        &JsWidgetState::default(),
        None,
        None,
        cfg,
    )
}

/// Renders a pre-transpiled widget hydrating `useState` / `usePersistedState` from `state`.
pub fn render_pretranspiled_js_widget_stateful(
    transpiled: &str,
    sources: &BTreeMap<String, Value>,
    theme: &Value,
    widget_config: &Value,
    state: &JsWidgetState,
    cfg: &JsRenderConfig,
) -> Result<JsRenderOutput, RuntimeError> {
    eval_js_inner(
        transpiled,
        sources,
        theme,
        widget_config,
        state,
        None,
        None,
        cfg,
    )
}

/// Invokes a widget UI closure (`onClick`, `onWheel`, `onDrag`, `onChange`, `onHover`) inside
/// a confined QuickJS-NG pass, capturing updated hook state and any queued `useAction()` calls.
#[allow(clippy::too_many_arguments)]
pub fn dispatch_js_event(
    transpiled: &str,
    sources: &BTreeMap<String, Value>,
    theme: &Value,
    widget_config: &Value,
    state: &JsWidgetState,
    cb_id: &str,
    payload: &Value,
    cfg: &JsRenderConfig,
) -> Result<JsRenderOutput, RuntimeError> {
    eval_js_inner(
        transpiled,
        sources,
        theme,
        widget_config,
        state,
        Some((cb_id, payload)),
        None,
        cfg,
    )
}

fn hash_widget_module(entry_name: &str, transpiled: &str, memory_limit_bytes: usize) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    entry_name.hash(&mut h);
    transpiled.hash(&mut h);
    memory_limit_bytes.hash(&mut h);
    h.finish()
}

fn init_vm_context(
    transpiled: &str,
    cfg: &JsRenderConfig,
) -> Result<(Runtime, Context, Arc<AtomicBool>), RuntimeError> {
    let rt = Runtime::new().map_err(|e| RuntimeError::Js(e.to_string()))?;
    rt.set_memory_limit(cfg.memory_limit_bytes);
    rt.set_max_stack_size(512 * 1024);

    let timed_out = Arc::new(AtomicBool::new(false));
    let deadline = Arc::new(Mutex::new(
        Instant::now() + Duration::from_millis(cfg.timeout_ms.max(1)),
    ));
    let timed_out_flag = Arc::clone(&timed_out);
    let deadline_ref = Arc::clone(&deadline);

    rt.set_interrupt_handler(Some(Box::new(move || {
        let expired = deadline_ref
            .lock()
            .map(|d| Instant::now() >= *d)
            .unwrap_or(false);
        if expired {
            timed_out_flag.store(true, Ordering::Relaxed);
            true
        } else {
            false
        }
    })));
    let ctx = Context::full(&rt).map_err(|e| RuntimeError::Js(e.to_string()))?;
    {
        let _pass_guard = PassInterruptGuard(&rt);
        ctx.with(|ctx| -> Result<(), RuntimeError> {
            let mut prelude_opts = EvalOptions::default();
            prelude_opts.filename = Some("@lightitup/ui".to_string());
            ctx.eval_with_options::<(), _>(PRELUDE_JS, prelude_opts)
                .catch(&ctx)
                .map_err(|e| format_caught(e, timed_out.load(Ordering::Relaxed)))?;

            let mut widget_opts = EvalOptions::default();
            widget_opts.filename = Some(cfg.entry_name.clone());
            ctx.eval_with_options::<(), _>(transpiled, widget_opts)
                .catch(&ctx)
                .map_err(|e| format_caught(e, timed_out.load(Ordering::Relaxed)))?;
            Ok(())
        })?;
    }

    Ok((rt, ctx, timed_out))
}

#[allow(clippy::too_many_arguments)]
fn run_vm_pass(
    rt: &Runtime,
    ctx: &Context,
    timed_out: &Arc<AtomicBool>,
    sources: &BTreeMap<String, Value>,
    theme: &Value,
    widget_config: &Value,
    state: &JsWidgetState,
    dispatch: Option<(&str, &Value)>,
    frame: Option<Frame3dInfo>,
    timeout_ms: u64,
    memory_limit_bytes: usize,
    force_gc: bool,
) -> Result<JsRenderOutput, RuntimeError> {
    timed_out.store(false, Ordering::Relaxed);
    let start = Instant::now();
    let deadline = start + Duration::from_millis(timeout_ms.max(1));
    let timed_out_flag = Arc::clone(timed_out);
    rt.set_interrupt_handler(Some(Box::new(move || {
        if Instant::now() >= deadline {
            timed_out_flag.store(true, Ordering::Relaxed);
            true
        } else {
            false
        }
    })));
    let _pass_guard = PassInterruptGuard(rt);

    let envelope_json = ctx.with(|ctx| -> Result<String, RuntimeError> {
        let sources_json = serde_json::to_string(sources)?;
        let theme_json = serde_json::to_string(theme)?;
        let config_json = serde_json::to_string(widget_config)?;
        let empty = json!({});
        let state_json = serde_json::to_string(&json!({
            "ephemeral": if state.ephemeral.is_object() { &state.ephemeral } else { &empty },
            "persisted": if state.persisted.is_object() { &state.persisted } else { &empty },
        }))?;
        let frame_json = match frame {
            Some(f) => serde_json::to_string(&f)?,
            None => "null".to_string(),
        };

        let invoke = if let Some((cb_id, payload)) = dispatch {
            let cb_json = serde_json::to_string(cb_id)?;
            let payload_json = serde_json::to_string(payload)?;
            format!(
                "globalThis.__lightitup_logs = []; globalThis.__lightitup_dispatch({sources_json}, {theme_json}, {config_json}, {state_json}, {cb_json}, {payload_json})"
            )
        } else {
            format!(
                "globalThis.__lightitup_logs = []; globalThis.__lightitup_render_stateful({sources_json}, {theme_json}, {config_json}, {state_json}, {frame_json})"
            )
        };

        let out_str: String = ctx
            .eval(invoke)
            .catch(&ctx)
            .map_err(|e| format_caught(e, timed_out.load(Ordering::Relaxed)))?;
        Ok(out_str)
    })?;

    let mut mem = rt.memory_usage().memory_used_size.max(0) as usize;
    if force_gc || mem > memory_limit_bytes / 2 {
        rt.run_gc();
        mem = rt.memory_usage().memory_used_size.max(0) as usize;
    }
    let eval_ms = start.elapsed().as_secs_f64() * 1000.0;

    #[derive(Deserialize)]
    struct RawEnvelope {
        tree: WidgetNode,
        #[serde(default)]
        state: JsWidgetState,
        #[serde(default)]
        actions: Vec<QueuedAction>,
        #[serde(default)]
        logs: Vec<String>,
    }

    let parsed: RawEnvelope = serde_json::from_str(&envelope_json)?;

    Ok(JsRenderOutput {
        tree: parsed.tree,
        console_logs: parsed.logs,
        js_memory_bytes: mem,
        eval_ms,
        state: parsed.state,
        queued_actions: parsed.actions,
    })
}

#[allow(clippy::too_many_arguments)]
fn eval_js_inner(
    transpiled: &str,
    sources: &BTreeMap<String, Value>,
    theme: &Value,
    widget_config: &Value,
    state: &JsWidgetState,
    dispatch: Option<(&str, &Value)>,
    frame: Option<Frame3dInfo>,
    cfg: &JsRenderConfig,
) -> Result<JsRenderOutput, RuntimeError> {
    let (rt, ctx, timed_out) = init_vm_context(transpiled, cfg)?;
    let _rt_guard = RuntimeGuard(&rt);
    run_vm_pass(
        &rt,
        &ctx,
        &timed_out,
        sources,
        theme,
        widget_config,
        state,
        dispatch,
        frame,
        cfg.timeout_ms,
        cfg.memory_limit_bytes,
        true,
    )
}

enum PoolJob {
    Eval {
        widget_id: String,
        transpiled: String,
        sources: BTreeMap<String, Value>,
        theme: Value,
        widget_config: Value,
        state: JsWidgetState,
        dispatch: Option<(String, Value)>,
        frame: Option<Frame3dInfo>,
        cfg: JsRenderConfig,
        reply: mpsc::SyncSender<Result<JsRenderOutput, RuntimeError>>,
    },
    Evict {
        widget_id: String,
    },
}

struct CachedWidgetVm {
    source_hash: u64,
    rt: Runtime,
    ctx: Context,
    timed_out: Arc<AtomicBool>,
    passes: u64,
}

/// Persistent single-threaded QuickJS-NG VM pool keyed by widget ID.
/// Keeps `PRELUDE_JS` and each widget's transpiled module warm across renders and interactions,
/// cutting drag/tick JS eval overhead from ~5-15 ms to sub-millisecond.
pub struct JsWidgetPool {
    tx: Mutex<Option<mpsc::Sender<PoolJob>>>,
    worker: Option<std::thread::JoinHandle<()>>,
}

impl Default for JsWidgetPool {
    fn default() -> Self {
        Self::new()
    }
}

impl JsWidgetPool {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel::<PoolJob>();
        let worker = std::thread::Builder::new()
            .name("lightitup-js-pool".into())
            .spawn(move || {
                let mut cache: HashMap<String, CachedWidgetVm> = HashMap::new();
                while let Ok(job) = rx.recv() {
                    match job {
                        PoolJob::Evict { widget_id } => {
                            cache.remove(&widget_id);
                        }
                        PoolJob::Eval {
                            widget_id,
                            transpiled,
                            sources,
                            theme,
                            widget_config,
                            state,
                            dispatch,
                            frame,
                            cfg,
                            reply,
                        } => {
                            let hash = hash_widget_module(
                                &cfg.entry_name,
                                &transpiled,
                                cfg.memory_limit_bytes,
                            );
                            let needs_init = match cache.get(&widget_id) {
                                Some(entry) => entry.source_hash != hash,
                                None => true,
                            };
                            if needs_init {
                                cache.remove(&widget_id);
                                match init_vm_context(&transpiled, &cfg) {
                                    Ok((rt, ctx, timed_out)) => {
                                        cache.insert(
                                            widget_id.clone(),
                                            CachedWidgetVm {
                                                source_hash: hash,
                                                rt,
                                                ctx,
                                                timed_out,
                                                passes: 0,
                                            },
                                        );
                                    }
                                    Err(err) => {
                                        let _ = reply.send(Err(err));
                                        continue;
                                    }
                                }
                            }

                            let res = {
                                let entry = cache.get_mut(&widget_id).expect("vm inserted");
                                entry.passes = entry.passes.wrapping_add(1);
                                let force_gc = entry.passes.is_multiple_of(32);
                                run_vm_pass(
                                    &entry.rt,
                                    &entry.ctx,
                                    &entry.timed_out,
                                    &sources,
                                    &theme,
                                    &widget_config,
                                    &state,
                                    dispatch.as_ref().map(|(c, v)| (c.as_str(), v)),
                                    frame,
                                    cfg.timeout_ms,
                                    cfg.memory_limit_bytes,
                                    force_gc,
                                )
                            };
                            if res.is_err() {
                                cache.remove(&widget_id);
                            }
                            let _ = reply.send(res);
                        }
                    }
                }
            })
            .expect("spawn lightitup-js-pool");
        Self {
            tx: Mutex::new(Some(tx)),
            worker: Some(worker),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn eval_widget(
        &self,
        widget_id: &str,
        transpiled: &str,
        sources: &BTreeMap<String, Value>,
        theme: &Value,
        widget_config: &Value,
        state: &JsWidgetState,
        dispatch: Option<(&str, &Value)>,
        cfg: &JsRenderConfig,
    ) -> Result<JsRenderOutput, RuntimeError> {
        self.eval_widget_with_frame(
            widget_id,
            transpiled,
            sources,
            theme,
            widget_config,
            state,
            dispatch,
            None,
            cfg,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn eval_widget_with_frame(
        &self,
        widget_id: &str,
        transpiled: &str,
        sources: &BTreeMap<String, Value>,
        theme: &Value,
        widget_config: &Value,
        state: &JsWidgetState,
        dispatch: Option<(&str, &Value)>,
        frame: Option<Frame3dInfo>,
        cfg: &JsRenderConfig,
    ) -> Result<JsRenderOutput, RuntimeError> {
        let (reply_tx, reply_rx) = mpsc::sync_channel(1);
        let job = PoolJob::Eval {
            widget_id: widget_id.to_string(),
            transpiled: transpiled.to_string(),
            sources: sources.clone(),
            theme: theme.clone(),
            widget_config: widget_config.clone(),
            state: state.clone(),
            dispatch: dispatch.map(|(c, v)| (c.to_string(), v.clone())),
            frame,
            cfg: cfg.clone(),
            reply: reply_tx,
        };
        let guard = self
            .tx
            .lock()
            .map_err(|_| RuntimeError::Js("JS pool mutex poisoned".into()))?;
        let Some(tx) = guard.as_ref() else {
            return Err(RuntimeError::Js("JS pool shut down".into()));
        };
        tx.send(job)
            .map_err(|_| RuntimeError::Js("JS pool worker exited".into()))?;
        drop(guard);
        reply_rx
            .recv()
            .map_err(|_| RuntimeError::Js("JS pool dropped reply".into()))?
    }

    pub fn evict(&self, widget_id: &str) {
        if let Ok(guard) = self.tx.lock()
            && let Some(tx) = guard.as_ref()
        {
            let _ = tx.send(PoolJob::Evict {
                widget_id: widget_id.to_string(),
            });
        }
    }
}

impl Drop for JsWidgetPool {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.tx.lock() {
            guard.take();
        }
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

fn format_caught(err: rquickjs::CaughtError<'_>, was_timeout: bool) -> RuntimeError {
    if was_timeout {
        return RuntimeError::Js("execution aborted: CPU slice timeout exceeded".to_string());
    }
    RuntimeError::Js(err.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use lightitup_protocol::NodeKind;
    use serde_json::json;

    #[test]
    fn supports_svg_d_prop_and_resets_logs_per_pass() {
        let tsx = r##"
export default function SvgWidget() {
  console.log("pass");
  return (
    <div style={{ width: 64, height: 64 }}>
      <svg d="M 4 4 L 28 28" style={{ width: 24, height: 24, stroke: "#ffffff" }} />
    </div>
  );
}
"##;
        let out = render_js_widget(
            tsx,
            &BTreeMap::new(),
            &json!({}),
            &json!({}),
            &JsRenderConfig::default(),
        )
        .unwrap();
        assert_eq!(out.tree.children[0].kind, NodeKind::Svg);
        assert_eq!(out.tree.children[0].svg.as_deref(), Some("M 4 4 L 28 28"));
        assert_eq!(out.console_logs, vec!["pass".to_string()]);
    }

    #[test]
    fn js_widget_pool_warms_vm_clears_logs_and_evicts() {
        let tsx = r#"
export default function CounterWidget() {
  const [n, setN] = useState(0);
  console.log("count", n);
  return (
    <div onClick={() => setN((prev) => prev + 1)} style={{ width: 80, height: 40 }}>
      <span>{String(n)}</span>
    </div>
  );
}
"#;
        let transpiled = transpile_tsx(tsx, "src/widget.tsx").unwrap();
        let cfg = JsRenderConfig::default();
        let pool = JsWidgetPool::new();
        let sources = BTreeMap::new();

        let out1 = pool
            .eval_widget(
                "w1",
                &transpiled,
                &sources,
                &json!({}),
                &json!({}),
                &JsWidgetState::default(),
                None,
                &cfg,
            )
            .unwrap();
        assert_eq!(out1.console_logs, vec!["count 0".to_string()]);
        let cb_id = out1
            .tree
            .handlers
            .on_click
            .as_deref()
            .and_then(|s| s.strip_prefix("cb:"))
            .expect("onClick id")
            .to_string();

        let out2 = pool
            .eval_widget(
                "w1",
                &transpiled,
                &sources,
                &json!({}),
                &json!({}),
                &out1.state,
                Some((cb_id.as_str(), &json!({ "x": 10, "y": 10 }))),
                &cfg,
            )
            .unwrap();
        assert_eq!(out2.tree.children[0].text.as_deref(), Some("1"));
        assert_eq!(
            out2.console_logs,
            vec!["count 1".to_string()],
            "warm VM pass must reset __lightitup_logs instead of accumulating"
        );

        pool.evict("w1");
        let out3 = pool
            .eval_widget(
                "w1",
                &transpiled,
                &sources,
                &json!({}),
                &json!({}),
                &JsWidgetState::default(),
                None,
                &cfg,
            )
            .unwrap();
        assert_eq!(out3.tree.children[0].text.as_deref(), Some("0"));
    }

    #[test]
    fn benchmarks_warm_pool_vs_cold_eval_on_hifi_widgets() {
        let manifest_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let root_dir = manifest_dir.parent().unwrap().parent().unwrap();

        let mut sources = BTreeMap::new();
        sources.insert(
            "system.time".into(),
            json!({
                "timeHms": "14:47:09",
                "timeHm": "14:47",
                "hour24": 14,
                "minute": 47,
                "second": 9,
                "weekday": "Saturday",
                "date": "2026-11-28",
                "unixMs": 1795852029000i64
            }),
        );
        sources.insert(
            "audio.fft".into(),
            json!({
                "active": true,
                "peak": 0.68,
                "rms": 0.42,
                "bands": [0.5, 0.7, 0.6, 0.4, 0.3, 0.25, 0.3, 0.4, 0.5, 0.45, 0.35, 0.2, 0.15, 0.1, 0.08, 0.05],
                "sampleRate": 48000,
                "frames": 512
            }),
        );
        sources.insert(
            "audio.volume".into(),
            json!({ "volume": 64, "scalar": 0.64, "muted": false }),
        );
        sources.insert(
            "media.now_playing".into(),
            json!({ "active": true, "status": "playing", "title": "Night Flight", "artist": "Casiopea" }),
        );
        sources.insert("system.cpu".into(), json!({ "usagePercent": 23 }));
        sources.insert("system.memory".into(), json!({ "usedPercent": 35 }));

        let candidates = ["eval-2d-hifi-opus", "eval-2d-hifi-kimi"];
        let pool = JsWidgetPool::new();
        let cfg = JsRenderConfig::default();

        for name in candidates {
            let widget_path = root_dir.join("examples").join(name).join("src").join("widget.tsx");
            if !widget_path.exists() {
                continue;
            }
            let src = std::fs::read_to_string(&widget_path).expect("read eval widget");
            let transpiled = transpile_tsx(&src, "src/widget.tsx").expect("transpile eval widget");
            let state = JsWidgetState::default();

            let mut cold_total = 0.0;
            for _ in 0..5 {
                let t0 = Instant::now();
                let _out = render_pretranspiled_js_widget_stateful(
                    &transpiled,
                    &sources,
                    &json!({}),
                    &json!({}),
                    &state,
                    &cfg,
                )
                .expect("cold eval");
                cold_total += t0.elapsed().as_secs_f64() * 1000.0;
            }
            let cold_avg = cold_total / 5.0;

            // 1 warmup call initializes the persistent VM in the pool; measure subsequent passes.
            let warm0 = pool
                .eval_widget(name, &transpiled, &sources, &json!({}), &json!({}), &state, None, &cfg)
                .expect("warm init");
            assert!(!warm0.tree.children.is_empty());

            let mut warm_total = 0.0;
            for _ in 0..10 {
                let t0 = Instant::now();
                let _out = pool
                    .eval_widget(name, &transpiled, &sources, &json!({}), &json!({}), &state, None, &cfg)
                    .expect("warm eval");
                warm_total += t0.elapsed().as_secs_f64() * 1000.0;
            }
            let warm_avg = warm_total / 10.0;
            println!(
                "[perf] {name}: cold_avg={cold_avg:.2}ms warm_avg={warm_avg:.2}ms (speedup={:.2}x)",
                cold_avg / warm_avg.max(0.01)
            );
            assert!(
                warm_avg < cold_avg,
                "expected warm JS pool ({warm_avg:.2}ms) faster than cold VM ({cold_avg:.2}ms) for {name}"
            );
        }
    }

    #[test]
    fn executes_tsx_widget_with_sources_and_canvas() {
        let tsx = r##"
export default function TestWidget() {
  const t = useSource("system.time");
  console.log("rendered", t.timeHm);
  return (
    <div className="flex flex-col p-4 bg-black/60 rounded-xl" style={{ width: 240, height: 120 }}>
      <span style={{ fontSize: 24, color: "#ffffff" }}>{t.timeHm}</span>
      <canvas
        width={100}
        height={20}
        draw={(ctx) => {
          ctx.bars(0, 0, 100, 20, [0.4, 0.8], { fill: "#7aa2f7", gap: 4 });
        }}
      />
    </div>
  );
}
"##;
        let mut sources = BTreeMap::new();
        sources.insert("system.time".to_string(), json!({ "timeHm": "17:45" }));

        let out = render_js_widget(
            tsx,
            &sources,
            &json!({}),
            &json!({}),
            &JsRenderConfig::default(),
        )
        .expect("widget should render");

        assert_eq!(out.tree.kind, NodeKind::Box);
        assert_eq!(out.tree.children.len(), 2);
        assert_eq!(out.tree.children[0].text.as_deref(), Some("17:45"));
        assert_eq!(out.tree.children[1].canvas_ops.len(), 1);
        assert_eq!(out.console_logs, vec!["rendered 17:45"]);
    }

    #[test]
    fn watchdog_aborts_infinite_loop() {
        let js = r#"
export default function Hang() {
  while (true) {}
}
"#;
        let cfg = JsRenderConfig {
            entry_name: "hang.tsx".into(),
            timeout_ms: 25,
            memory_limit_bytes: 8 * 1024 * 1024,
        };
        let err = render_js_widget(js, &BTreeMap::new(), &json!({}), &json!({}), &cfg)
            .expect_err("infinite loop should abort");
        assert!(err.to_string().contains("timeout") || err.to_string().contains("interrupted"));
    }

    #[test]
    fn soak_test_repeated_js_evals_stay_bounded() {
        let tsx = r#"
export default function SoakWidget() {
  const t = useSource("system.time");
  return (
    <div style={{ width: 200, height: 80 }}>
      <span style={{ fontSize: 20 }}>{t?.timeHm ?? "00:00"}</span>
    </div>
  );
}
"#;
        let compiled = transpile_tsx(tsx, "soak.tsx").expect("transpile");
        let mut sources = BTreeMap::new();
        for i in 0..100u32 {
            sources.insert("system.time".to_string(), json!({ "timeHm": format!("09:{:02}", i % 60) }));
            let out = render_pretranspiled_js_widget(
                &compiled,
                &sources,
                &json!({}),
                &json!({}),
                &JsRenderConfig::default(),
            )
            .expect("eval should succeed");
            assert!(
                out.js_memory_bytes < 2 * 1024 * 1024,
                "JS heap exceeded 2 MB bound: {} bytes",
                out.js_memory_bytes
            );
        }
    }

    #[test]
    fn stateful_js_closures_persist_hooks_and_queue_actions() {
        let tsx = r#"
export default function CounterWidget() {
  const [count, setCount] = useState(0);
  const [saved, setSaved] = usePersistedState("saved", 10);
  const bump = useAction("bump");
  return (
    <div style={{ width: 200, height: 60 }}>
      <span
        key="btn"
        onClick={() => {
          setCount((c) => c + 1);
          setSaved((s) => s + 5);
          bump({ step: 1 });
        }}
      >
        {`${count}:${saved}`}
      </span>
    </div>
  );
}
"#;
        let compiled = transpile_tsx(tsx, "counter.tsx").unwrap();
        let cfg = JsRenderConfig::default();
        let sources = BTreeMap::new();

        let r0 = render_pretranspiled_js_widget_stateful(
            &compiled,
            &sources,
            &json!({}),
            &json!({}),
            &JsWidgetState::default(),
            &cfg,
        )
        .unwrap();
        assert_eq!(r0.tree.children[0].text.as_deref(), Some("0:10"));
        let handler = r0.tree.children[0]
            .handlers
            .on_click
            .as_deref()
            .unwrap()
            .strip_prefix("cb:")
            .unwrap();

        let r1 = dispatch_js_event(
            &compiled,
            &sources,
            &json!({}),
            &json!({}),
            &r0.state,
            handler,
            &json!({}),
            &cfg,
        )
        .unwrap();
        assert_eq!(r1.tree.children[0].text.as_deref(), Some("1:15"));
        assert_eq!(r1.queued_actions.len(), 1);
        assert_eq!(r1.queued_actions[0].action, "bump");

        let r2 = dispatch_js_event(
            &compiled,
            &sources,
            &json!({}),
            &json!({}),
            &r1.state,
            handler,
            &json!({}),
            &cfg,
        )
        .unwrap();
        assert_eq!(r2.tree.children[0].text.as_deref(), Some("2:20"));
    }

    #[test]
    fn executes_3d_canvas_scene3d_and_wgsl_shader_tsx() {
        let tsx = r##"
export default function ThreeD() {
  return (
    <div style={{ width: 320, height: 180, display: "flex", flexDirection: "row" }}>
      <canvas3d
        width={160}
        height={180}
        draw={(ctx) => {
          ctx.camera([0, 1.5, 4.0], [0, 0, 0]);
          ctx.light([4, 5, 3], { color: "#ffffff", intensity: 1.3 });
          ctx.torus({ color: "#ff5a36", metallic: 0.8 });
        }}
      />
      <shader
        width={160}
        height={180}
        time={1.25}
        audioBands={[0.2, 0.5, 0.8]}
        wgsl="return vec4<f32>(in.uv, u.resolution_time.z * 0.2, 1.0);"
      />
    </div>
  );
}
"##;
        let out = render_js_widget(
            tsx,
            &BTreeMap::new(),
            &json!({}),
            &json!({}),
            &JsRenderConfig::default(),
        )
        .expect("3D TSX should eval cleanly");
        assert_eq!(out.tree.children.len(), 2);
        assert_eq!(out.tree.children[0].kind, lightitup_protocol::NodeKind::Canvas3d);
        assert_eq!(
            out.tree.children[0].scene3d.as_ref().unwrap().meshes[0].primitive,
            "torus"
        );
        assert_eq!(out.tree.children[1].kind, lightitup_protocol::NodeKind::Canvas3d);
        assert_eq!(
            out.tree.children[1].scene3d.as_ref().unwrap().shader.as_ref().unwrap().time,
            1.25
        );
    }
    fn scene_of(draw_body: &str) -> lightitup_protocol::Scene3dSpec {
        let tsx = format!(
            "export default function W() {{ return <canvas3d width={{200}} height={{100}} draw={{(ctx) => {{ {draw_body} }}}} />; }}"
        );
        let out = render_js_widget(&tsx, &BTreeMap::new(), &json!({}), &json!({}), &JsRenderConfig::default())
            .expect("3D TSX should eval cleanly");
        out.tree.scene3d.expect("canvas3d scene")
    }

    #[test]
    fn recorder_flattens_material_and_converts_radians() {
        let s = scene_of("ctx.sphere({ rotation: [Math.PI, 0, 0], material: { roughness: 0.3, wgsl: 'x' } });");
        let m = &s.meshes[0];
        assert!((m.rotation_deg[0] - 180.0).abs() < 1e-3, "{:?}", m.rotation_deg);
        assert_eq!(m.roughness, 0.3);
        assert_eq!(m.wgsl.as_deref(), Some("x"));
        assert_eq!((m.color.as_str(), m.metalness), ("#ffffff", 0.0), "three.js defaults");
        assert!(s.diagnostics.is_empty(), "{:?}", s.diagnostics);
    }

    #[test]
    fn recorder_flags_unknown_prop_with_suggestion() {
        let s = scene_of("ctx.box({ metalnes: 1 }); ctx.light('point', { positon: [1, 2, 3] });");
        let d = &s.diagnostics;
        assert_eq!(d.len(), 2, "{d:?}");
        assert_eq!(d[0].code, "unknown_prop");
        assert!(d[0].hint.as_deref().unwrap().contains("did you mean \"metalness\"?"), "{:?}", d[0].hint);
        assert!(d[1].hint.as_deref().unwrap().contains("\"position\""));
    }

    #[test]
    fn recorder_drops_non_finite_numbers_with_warning() {
        let s = scene_of("ctx.box({ position: [NaN, 0, 0], roughness: 'shiny' });");
        assert_eq!(s.meshes[0].position, [0.0, 0.0, 0.0]);
        assert_eq!(s.meshes[0].roughness, 1.0);
        assert_eq!(s.diagnostics.iter().filter(|d| d.code == "invalid_value").count(), 2, "{:?}", s.diagnostics);
    }

    #[test]
    fn pixel_to_world_maps_corners() {
        let s = scene_of(
            "ctx.camera([0, 0, 10], [0, 0, 0], { fov: 90 });
             ctx.box({ position: ctx.pixelToWorld(0, 0) });
             ctx.box({ position: ctx.pixelToWorld(100, 50) });
             ctx.box({ scale: ctx.worldPerPixel() });",
        );
        let p0 = s.meshes[0].position;
        assert!((p0[0] + 20.0).abs() < 1e-3 && (p0[1] - 10.0).abs() < 1e-3 && p0[2].abs() < 1e-3, "{p0:?}");
        assert!(s.meshes[1].position.iter().all(|v| v.abs() < 1e-3));
        assert!((s.meshes[2].scale[0] - 0.2).abs() < 1e-4);
        assert_eq!(s.camera.fov_deg, 90.0);
        assert!(s.diagnostics.is_empty(), "{:?}", s.diagnostics);
    }

    #[test]
    fn pixel_to_world_without_camera_warns() {
        let s = scene_of("ctx.box({ position: ctx.pixelToWorld(10, 10) });");
        assert!(s.diagnostics.iter().any(|d| d.code == "camera_not_set"));
    }

    #[test]
    fn group_and_instances_record_parents() {
        let s = scene_of(
            "ctx.group({ position: [1, 0, 0] }, () => {
                ctx.group({ rotationDeg: [0, 90, 0] }, () => { ctx.box(); });
                ctx.instances('sphere', [{ position: [1, 0, 0] }, { position: [2, 0, 0], color: '#f00' }], { roughness: 0.5 });
             });
             ctx.box();",
        );
        assert_eq!(s.meshes[0].parents.len(), 2);
        assert_eq!(s.meshes[0].parents[1].rotation_deg, [0.0, 90.0, 0.0]);
        assert_eq!(s.meshes[1].parents.len(), 1);
        assert_eq!(s.meshes[1].instances.len(), 2);
        assert_eq!(s.meshes[1].instances[1].color.as_deref(), Some("#f00"));
        assert_eq!(s.meshes[2].parents.len(), 0);
    }

    #[test]
    fn light_accepts_kind_string_and_legacy_array() {
        let s = scene_of(
            "ctx.light('spot', { position: [0, 5, 0], angle: Math.PI / 6, castShadow: true });
             ctx.light([4, 5, 3], { kind: 'point', intensity: 2 });",
        );
        use lightitup_protocol::LightKind;
        assert_eq!(s.lights[0].kind, LightKind::Spot);
        assert!((s.lights[0].angle_deg - 30.0).abs() < 1e-3);
        assert!(s.lights[0].cast_shadow);
        assert_eq!(s.lights[1].kind, LightKind::Point);
        assert_eq!(s.lights[1].position, [4.0, 5.0, 3.0]);
        assert_eq!(s.lights[1].intensity, 2.0);
    }

    #[test]
    fn opacity_sets_transparent_and_scene_settings_record() {
        let s = scene_of(
            "ctx.box({ opacity: 0.4 }); ctx.toneMapping('aces'); ctx.exposure(1.5);
             ctx.bloom({ strength: 0.8 }); ctx.fog({ color: '#000', density: 0.1 });
             ctx.environment({ wgsl: 'fn sky(d: vec3f) -> vec3f { return d; }', background: true });
             ctx.geometry({ positions: [0,0,0, 1,0,0, 0,1,0] }, { key: 'tri' });
             ctx.model('asset://ship.glb', { scale: 2 });",
        );
        assert!(s.meshes[0].transparent);
        assert_eq!(s.tone_mapping, lightitup_protocol::ToneMapping::Aces);
        assert_eq!(s.exposure, 1.5);
        assert_eq!(s.bloom.as_ref().unwrap().strength, 0.8);
        assert_eq!(s.fog.as_ref().unwrap().density, Some(0.1));
        assert!(s.environment.as_ref().unwrap().background);
        assert_eq!(s.meshes[1].geometry.as_ref().unwrap().positions.len(), 9);
        assert_eq!(s.meshes[1].key.as_deref(), Some("tri"));
        assert_eq!(s.meshes[2].model.as_deref(), Some("asset://ship.glb"));
        assert_eq!(s.meshes[2].scale, [2.0, 2.0, 2.0]);
        assert_eq!((s.width, s.height), (Some(200.0), Some(100.0)));
        assert!(s.diagnostics.is_empty(), "{:?}", s.diagnostics);
    }

    #[test]
    fn procedural_mesh_builders_and_ring_outer_radius_emit_clean_geometry() {
        let s = scene_of(
            "ctx.lathe([[0.3, -0.5], [0.5, 0], [0.25, 0.5]], { segments: 16, key: 'vase', roughness: 0.4 });
             ctx.loft([
               [[0.4, -0.4, 0], [0, -0.4, -0.4], [-0.4, -0.4, 0], [0, -0.4, 0.4]],
               [[0.2,  0.4, 0], [0,  0.4, -0.3], [-0.2,  0.4, 0], [0,  0.4, 0.3]],
             ], { key: 'bust', color: '#f0ece6' });
             ctx.tube([[0, 0, 0], [0.2, 0.3, 0.1], [0.4, 0.4, -0.1]], (t) => 0.08 * (1 - 0.5 * t), { radialSegments: 8, radiusY: 0.04, key: 'curl' });
             ctx.extrude([[-0.4, 0], [0.4, 0], [0.2, 0.25], [0.4, 0.5], [-0.4, 0.5], [-0.2, 0.25]], 0.12, { key: 'crown', metalness: 0.9 });
             ctx.ring({ innerRadius: 0.3, outerRadius: 0.7, key: 'halo' });",
        );
        assert!(s.diagnostics.is_empty(), "expected 0 diagnostics, got {:?}", s.diagnostics);
        assert_eq!(s.meshes.len(), 5);
        for (i, name) in ["vase", "bust", "curl", "crown"].iter().enumerate() {
            let m = &s.meshes[i];
            assert_eq!(m.key.as_deref(), Some(*name));
            assert_eq!(m.primitive, "custom");
            let g = m.geometry.as_ref().expect("geometry present");
            assert!(g.positions.len() >= 12, "{name} positions too short");
            assert!(g.normals.is_empty(), "{name} should leave normals empty for native Rust smooth normals");
            assert!(g.indices.len() >= 12 && g.indices.len() % 3 == 0, "{name} indices invalid");
        }
        let ring = &s.meshes[4];
        assert_eq!(ring.key.as_deref(), Some("halo"));
        assert_eq!(ring.inner_radius, Some(0.3));
        assert_eq!(ring.radius, Some(0.7));
    }

    #[test]
    fn canvas3d_frame_and_picking_handler_routing() {
        let src = r#"
          export default function App() {
            const [canvasHit, setCanvasHit] = useState("none");
            const [meshHit, setMeshHit] = useState("none");
            return (
              <canvas3d
                width={200}
                height={100}
                animate
                fps={30}
                orbit
                onMeshClick={(ev) => setCanvasHit("canvas:" + (ev.hit?.key ?? "miss"))}
                draw={(ctx, frame) => {
                  ctx.camera([0, 0, 5], [0, 0, 0]);
                  ctx.box({
                    key: "cube",
                    position: [frame.time, 0, 0],
                    onClick: (ev) => setMeshHit("mesh:" + ev.key),
                  });
                }}
              />
            );
          }
        "#;
        let transpiled = transpile_tsx(src, "widget.tsx").unwrap();
        let pool = JsWidgetPool::new();
        let out = pool
            .eval_widget_with_frame(
                "pick-test",
                &transpiled,
                &BTreeMap::new(),
                &json!({}),
                &json!({}),
                &JsWidgetState::default(),
                None,
                Some(Frame3dInfo { time: 1.5, dt: 0.016, index: 3 }),
                &JsRenderConfig::default(),
            )
            .unwrap();
        let scene = out.tree.scene3d.as_ref().expect("scene3d emitted");
        assert!(scene.animate);
        assert_eq!(scene.fps, Some(30));
        assert!(scene.js_animated);
        assert!(scene.orbit);
        assert!(scene.pickable);
        assert!((scene.meshes[0].position[0] - 1.5).abs() < 1e-4);

        let cb_id = out
            .tree
            .handlers
            .on_click
            .as_deref()
            .and_then(|s| s.strip_prefix("cb:"))
            .expect("onClick callback");
        let after = pool
            .eval_widget_with_frame(
                "pick-test",
                &transpiled,
                &BTreeMap::new(),
                &json!({}),
                &json!({}),
                &out.state,
                Some((
                    cb_id,
                    &json!({
                        "x": 100.0,
                        "y": 50.0,
                        "hit": { "key": "cube", "meshIndex": 0, "distance": 4.0, "point": [0, 0, 0.5], "normal": [0, 0, 1] }
                    }),
                )),
                Some(Frame3dInfo { time: 1.5, dt: 0.016, index: 4 }),
                &JsRenderConfig::default(),
            )
            .unwrap();
        let persisted_ephemeral = serde_json::to_string(&after.state.ephemeral).unwrap();
        assert!(persisted_ephemeral.contains("canvas:cube"), "{persisted_ephemeral}");
        assert!(persisted_ephemeral.contains("mesh:cube"), "{persisted_ephemeral}");
    }
}
