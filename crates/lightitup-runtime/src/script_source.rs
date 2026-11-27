//! Confined `rquickjs` + `oxc` script transformer for derived topics (`kind = "script"`).

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use rquickjs::context::EvalOptions;
use rquickjs::{CatchResultExt, Context, Runtime};
use serde_json::Value;

use crate::{RuntimeError, transpile_tsx};

struct ScriptGuard<'a>(&'a Runtime);

impl Drop for ScriptGuard<'_> {
    fn drop(&mut self) {
        self.0.set_interrupt_handler(None);
        self.0.run_gc();
    }
}

/// Runs a pure JS/TS transformer module (`export default function transform(inputs) { ... }`)
/// in an isolated 8 MB QuickJS-NG sandbox with strict CPU slice limits.
pub fn run_script_transformer(
    script_code: &str,
    entry_name: &str,
    inputs: &BTreeMap<String, Value>,
    timeout_ms: u64,
) -> Result<Value, RuntimeError> {
    let transpiled = transpile_tsx(script_code, entry_name)?;

    let rt = Runtime::new().map_err(|e| RuntimeError::Js(e.to_string()))?;
    rt.set_memory_limit(8 * 1024 * 1024);
    rt.set_max_stack_size(512 * 1024);

    let timed_out = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&timed_out);
    let start = Instant::now();
    let deadline = start + Duration::from_millis(timeout_ms.max(10));

    rt.set_interrupt_handler(Some(Box::new(move || {
        if Instant::now() >= deadline {
            flag.store(true, Ordering::Relaxed);
            true
        } else {
            false
        }
    })));
    let _guard = ScriptGuard(&rt);

    let ctx = Context::full(&rt).map_err(|e| RuntimeError::Js(e.to_string()))?;
    let inputs_json = serde_json::to_string(inputs)?;

    let out_json = ctx.with(|ctx| -> Result<String, RuntimeError> {
        let mut opts = EvalOptions::default();
        opts.filename = Some(entry_name.to_string());
        ctx.eval_with_options::<(), _>(transpiled, opts)
            .catch(&ctx)
            .map_err(|e| {
                if timed_out.load(Ordering::Relaxed) {
                    RuntimeError::Js("script transformer timed out".into())
                } else {
                    RuntimeError::Js(e.to_string())
                }
            })?;

        let call_js = format!(
            "(() => {{ const fn = globalThis.__widget_default; if (typeof fn !== 'function') throw new Error('script must `export default function transform(inputs)`'); const res = fn({inputs_json}); return JSON.stringify(res === undefined ? null : res); }})()"
        );
        let raw: String = ctx.eval(call_js).catch(&ctx).map_err(|e| {
            if timed_out.load(Ordering::Relaxed) {
                RuntimeError::Js("script transformer timed out".into())
            } else {
                RuntimeError::Js(e.to_string())
            }
        })?;
        Ok(raw)
    })?;

    Ok(serde_json::from_str(&out_json)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn transforms_multiple_topics_into_derived_payload() {
        let code = r#"
export default function transform(inputs: Record<string, any>) {
  const cpu = inputs["system.cpu"]?.usage ?? 0;
  const mem = inputs["system.memory"]?.usagePercent ?? 0;
  return {
    pressure: Math.round((cpu * 0.6 + mem * 0.4) * 10) / 10,
    hot: cpu > 75 || mem > 85
  };
}
"#;
        let mut inputs = BTreeMap::new();
        inputs.insert("system.cpu".into(), json!({ "usage": 50 }));
        inputs.insert("system.memory".into(), json!({ "usagePercent": 60 }));

        let out = run_script_transformer(code, "derive.ts", &inputs, 100)
            .expect("script transformer should pass");
        assert_eq!(out["pressure"], 54.0);
        assert_eq!(out["hot"], false);
    }
}
