//! Tier 3 Zero-VM `declarative` widget runtime: parses JSON or TOML `WidgetNode` templates
//! cleanly in Rust and substitutes `{{topic.path | fallback}}` expressions against live data.

use std::collections::BTreeMap;

use lightitup_protocol::WidgetNode;
use serde_json::{Map, Value};

use crate::RuntimeError;

/// Evaluates a JSON or TOML declarative `WidgetNode` template with zero JS/child-process VM.
pub fn render_declarative_widget(
    template_src: &str,
    entry_name: &str,
    sources: &BTreeMap<String, Value>,
    theme: &Value,
    config: &Value,
) -> Result<WidgetNode, RuntimeError> {
    let mut raw: Value = if entry_name.to_ascii_lowercase().ends_with(".toml") {
        let toml_val: toml::Value = toml::from_str(template_src)
            .map_err(|e| RuntimeError::Declarative(format!("invalid declarative TOML: {e}")))?;
        serde_json::to_value(toml_val)?
    } else {
        serde_json::from_str(template_src)?
    };

    let mut root_ctx = Map::new();
    for (k, v) in sources {
        root_ctx.insert(k.clone(), v.clone());
    }
    root_ctx.insert(
        "sources".into(),
        Value::Object(sources.iter().map(|(k, v)| (k.clone(), v.clone())).collect()),
    );
    root_ctx.insert("theme".into(), theme.clone());
    root_ctx.insert("config".into(), config.clone());
    let ctx_val = Value::Object(root_ctx);

    substitute_placeholders(&mut raw, &ctx_val);

    let node: WidgetNode = serde_json::from_value(raw)?;
    Ok(node)
}

fn substitute_placeholders(val: &mut Value, ctx: &Value) {
    match val {
        Value::String(s) => {
            if s.contains("{{") {
                *s = interpolate_str(s, ctx);
            }
        }
        Value::Array(arr) => {
            for item in arr {
                substitute_placeholders(item, ctx);
            }
        }
        Value::Object(obj) => {
            for (_, v) in obj.iter_mut() {
                substitute_placeholders(v, ctx);
            }
        }
        _ => {}
    }
}

fn interpolate_str(input: &str, ctx: &Value) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else {
            out.push_str(&rest[start..]);
            return out;
        };
        let expr = after[..end].trim();
        let (path, fallback) = match expr.split_once('|') {
            Some((p, fb)) => (p.trim(), Some(fb.trim())),
            None => (expr, None),
        };
        if let Some(resolved) = lookup_path(ctx, path) {
            out.push_str(&value_to_display(resolved));
        } else if let Some(fb) = fallback {
            out.push_str(fb);
        }
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    out
}

/// Resolves dotted paths even when top-level keys contain dots (e.g. `system.cpu.usage`).
fn lookup_path<'a>(ctx: &'a Value, path: &str) -> Option<&'a Value> {
    let Value::Object(root) = ctx else {
        return None;
    };
    // First try longest matching top-level key prefix (handles `system.cpu.usage` -> key `system.cpu` + field `usage`).
    if let Some(exact) = root.get(path) {
        return Some(exact);
    }
    let parts: Vec<&str> = path.split('.').collect();
    for split in (1..parts.len()).rev() {
        let prefix = parts[..split].join(".");
        if let Some(mut cur) = root.get(&prefix) {
            let mut matched = true;
            for seg in &parts[split..] {
                cur = match cur {
                    Value::Object(map) => match map.get(*seg) {
                        Some(v) => v,
                        None => {
                            matched = false;
                            break;
                        }
                    },
                    Value::Array(arr) => match seg.parse::<usize>().ok().and_then(|i| arr.get(i)) {
                        Some(v) => v,
                        None => {
                            matched = false;
                            break;
                        }
                    },
                    _ => {
                        matched = false;
                        break;
                    }
                };
            }
            if matched {
                return Some(cur);
            }
        }
    }
    None
}

fn value_to_display(val: &Value) -> String {
    match val {
        Value::Null => String::new(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lightitup_protocol::NodeKind;
    use serde_json::json;

    #[test]
    fn renders_declarative_json_template_with_dotted_topics_and_fallbacks() {
        let tpl = r#"{
          "kind": "Box",
          "className": "flex flex-col p-4",
          "style": { "width": 220, "height": 90, "background": "{{theme.bg | #141413}}" },
          "children": [
            { "kind": "Text", "text": "{{system.time.timeHm | 00:00}}" },
            { "kind": "Text", "text": "CPU {{system.cpu.usage}}% · Core0 {{system.cpu.cores.0}}%" }
          ]
        }"#;

        let mut sources = BTreeMap::new();
        sources.insert("system.time".into(), json!({ "timeHm": "09:41" }));
        sources.insert("system.cpu".into(), json!({ "usage": 34, "cores": [18, 42] }));

        let node = render_declarative_widget(
            tpl,
            "widget.json",
            &sources,
            &json!({}),
            &json!({}),
        )
        .expect("declarative render should pass");

        assert_eq!(node.kind, NodeKind::Box);
        assert_eq!(node.style.background.as_deref(), Some("#141413"));
        assert_eq!(node.children[0].text.as_deref(), Some("09:41"));
        assert_eq!(node.children[1].text.as_deref(), Some("CPU 34% · Core0 18%"));
    }

    #[test]
    fn renders_declarative_toml_template() {
        let toml_tpl = r##"
kind = "Box"
[style]
width = 160
height = 60
background = "#222"

[[children]]
kind = "Text"
text = "Hello {{config.user | World}}"
"##;
        let node = render_declarative_widget(
            toml_tpl,
            "view.toml",
            &BTreeMap::new(),
            &json!({}),
            &json!({ "user": "LightItUp" }),
        )
        .expect("TOML declarative render should pass");
        assert_eq!(node.children[0].text.as_deref(), Some("Hello LightItUp"));
    }
}
