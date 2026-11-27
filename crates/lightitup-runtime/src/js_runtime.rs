use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use lightitup_protocol::WidgetNode;
use rquickjs::context::EvalOptions;
use rquickjs::{CatchResultExt, Context, Runtime};
use serde_json::Value;

use crate::{RuntimeError, transpile_tsx};

const PRELUDE_JS: &str = include_str!("prelude.js");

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
}

/// Executes a TSX/JSX/JS widget inside a confined QuickJS-NG VM with memory & CPU limits.
pub fn render_js_widget(
    source_code: &str,
    sources: &BTreeMap<String, Value>,
    theme: &Value,
    widget_config: &Value,
    cfg: &JsRenderConfig,
) -> Result<JsRenderOutput, RuntimeError> {
    let transpiled = transpile_tsx(source_code, &cfg.entry_name)?;

    let rt = Runtime::new().map_err(|e| RuntimeError::Js(e.to_string()))?;
    rt.set_memory_limit(cfg.memory_limit_bytes);
    rt.set_max_stack_size(512 * 1024);

    let timed_out = Arc::new(AtomicBool::new(false));
    let timed_out_flag = Arc::clone(&timed_out);
    let start = Instant::now();
    let deadline = start + Duration::from_millis(cfg.timeout_ms.max(1));

    rt.set_interrupt_handler(Some(Box::new(move || {
        if Instant::now() >= deadline {
            timed_out_flag.store(true, Ordering::Relaxed);
            true
        } else {
            false
        }
    })));

    let ctx = Context::full(&rt).map_err(|e| RuntimeError::Js(e.to_string()))?;

    let (tree_json, logs_json) = ctx.with(|ctx| -> Result<(String, String), RuntimeError> {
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

        let sources_json = serde_json::to_string(sources)?;
        let theme_json = serde_json::to_string(theme)?;
        let config_json = serde_json::to_string(widget_config)?;

        let invoke = format!(
            "globalThis.__lightitup_render({sources_json}, {theme_json}, {config_json})"
        );
        let tree_str: String = ctx
            .eval(invoke)
            .catch(&ctx)
            .map_err(|e| format_caught(e, timed_out.load(Ordering::Relaxed)))?;

        let logs_str: String = ctx
            .eval("JSON.stringify(globalThis.__lightitup_logs || [])")
            .catch(&ctx)
            .map_err(|e| format_caught(e, timed_out.load(Ordering::Relaxed)))?;

        Ok((tree_str, logs_str))
    })?;

    rt.set_interrupt_handler(None);
    let mem = rt.memory_usage().memory_used_size.max(0) as usize;
    let eval_ms = start.elapsed().as_secs_f64() * 1000.0;

    let tree: WidgetNode = serde_json::from_str(&tree_json)?;
    let console_logs: Vec<String> = serde_json::from_str(&logs_json)?;

    Ok(JsRenderOutput {
        tree,
        console_logs,
        js_memory_bytes: mem,
        eval_ms,
    })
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
}
