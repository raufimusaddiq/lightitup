//! Native Windows conformance tests for the Tier-3 declarative runtime, TSX
//! module-export rewriting and the WebView2 HTML bridge confinement/escaping.

use std::collections::BTreeMap;
use std::path::PathBuf;

use lightitup_runtime::{
    build_webview_bridge_html, prepare_webview_session, render_declarative_widget, transpile_tsx,
};
use serde_json::{Value, json};

fn sources(entries: &[(&str, Value)]) -> BTreeMap<String, Value> {
    entries
        .iter()
        .map(|(k, v)| ((*k).to_string(), v.clone()))
        .collect()
}

fn node_json(template: &str, entry: &str, src: &BTreeMap<String, Value>, theme: &Value) -> Value {
    let node = render_declarative_widget(template, entry, src, theme, &json!({}))
        .expect("declarative template should render");
    serde_json::to_value(node).expect("rendered node should serialize")
}

#[test]
fn dotted_key_prefix_wins_without_parent_key() {
    // `system` does not exist; the dotted top-level key `system.cpu` must be
    // split at the longest prefix and the nested `usage` resolved.
    let src = sources(&[("system.cpu", json!({ "usage": 34 }))]);
    let tpl = r#"{"kind":"Box","children":[{"kind":"Text","text":"{{system.cpu.usage}}"}]}"#;
    let node = node_json(tpl, "widget.json", &src, &json!({}));
    assert_eq!(node["children"][0]["text"], json!("34"));
}

#[test]
fn dotted_key_does_not_shadow_longer_dotted_key() {
    // Both `system` and `system.cpu` exist; the longest prefix (`system.cpu`)
    // must be selected, not the shorter `system`.
    let src = sources(&[
        ("system", json!({ "cpu": { "usage": 1 } })),
        ("system.cpu", json!({ "usage": 2 })),
    ]);
    let tpl = r#"{"kind":"Box","children":[{"kind":"Text","text":"{{system.cpu.usage}}"}]}"#;
    let node = node_json(tpl, "widget.json", &src, &json!({}));
    assert_eq!(node["children"][0]["text"], json!("2"));
}

#[test]
fn array_index_lookup_and_out_of_bounds_and_non_numeric() {
    let src = sources(&[("system.cpu", json!({ "cores": [18, 42] }))]);
    let tpl = r#"{"kind":"Box","children":[{"kind":"Text","text":"{{system.cpu.cores.0}}|{{system.cpu.cores.1}}|{{system.cpu.cores.9 | OOB}}|{{system.cpu.cores.nope | NN}}"}]}"#;
    let node = node_json(tpl, "widget.json", &src, &json!({}));
    assert_eq!(node["children"][0]["text"], json!("18|42|OOB|NN"));
}

#[test]
fn fallback_semantics_with_and_without_pipe() {
    let src = sources(&[]);
    let tpl = r#"{"kind":"Box","children":[{"kind":"Text","text":"[{{missing.path | fallback}}][{{missing.path}}]"}]}"#;
    let node = node_json(tpl, "widget.json", &src, &json!({}));
    assert_eq!(node["children"][0]["text"], json!("[fallback][]"));
}

#[test]
fn substitution_is_single_pass_and_not_recursive() {
    let src = sources(&[("a", json!("{{b}}")), ("b", json!("LEAK"))]);
    let tpl = r#"{"kind":"Box","children":[{"kind":"Text","text":"{{a}}"}]}"#;
    let node = node_json(tpl, "widget.json", &src, &json!({}));
    // The inserted value happens to look like a placeholder; it must not be
    // re-expanded into the `b` source.
    assert_eq!(node["children"][0]["text"], json!("{{b}}"));
}

#[test]
fn structural_values_and_keys_are_preserved() {
    let src = sources(&[]);
    let tpl = r#"{"kind":"Box","style":{"width":220,"height":90,"background":"{{theme.bg | #111}}"},"children":[{"kind":"Text","text":"x"},{"kind":"Text","text":"y"}]}"#;
    let node = node_json(tpl, "widget.json", &src, &json!({ "bg": "#abc" }));
    assert_eq!(node["style"]["width"], json!(220.0));
    assert_eq!(node["style"]["height"], json!(90.0));
    assert_eq!(node["style"]["background"], json!("#abc"));
    assert_eq!(node["children"].as_array().unwrap().len(), 2);
    assert_eq!(node["kind"], json!("Box"));
}

#[test]
fn toml_template_keys_and_arrays_are_preserved() {
    let src = sources(&[]);
    let tpl = r##"
kind = "Box"
[style]
width = 160
height = 60
background = "#222"

[[children]]
kind = "Text"
text = "Hello {{config.user | World}}"

[[children]]
kind = "Text"
text = "{{config.user}}"
"##;
    let node = render_declarative_widget(
        tpl,
        "view.toml",
        &src,
        &json!({}),
        &json!({ "user": "LightItUp" }),
    )
    .expect("TOML declarative render should pass");
    let node = serde_json::to_value(node).expect("rendered node should serialize");
    assert_eq!(node["style"]["width"], json!(160.0));
    assert_eq!(node["children"].as_array().unwrap().len(), 2);
    assert_eq!(node["children"][0]["text"], json!("Hello LightItUp"));
    assert_eq!(node["children"][1]["text"], json!("LightItUp"));
}

#[test]
fn tsx_default_export_rewrites_to_global_binding() {
    let src = r#"export default function Demo() { return <div>hi</div>; }"#;
    let js = transpile_tsx(src, "widget.tsx").expect("transpile should succeed");
    assert!(
        js.contains("globalThis.__widget_default = function Demo"),
        "missing default-export rewrite:\n{js}"
    );
    assert!(
        !js.contains("export default"),
        "raw default export remained:\n{js}"
    );
}

#[test]
fn tsx_named_export_strips_keyword_and_preserves_non_export_lines() {
    let src = "const answer = 42;\nexport const doubled = answer * 2;\nexport default doubled;\n";
    let js = transpile_tsx(src, "widget.tsx").expect("transpile should succeed");
    assert!(
        js.contains("const answer = 42;"),
        "non-export line changed:\n{js}"
    );
    assert!(
        js.contains("const doubled = answer * 2;"),
        "named export not stripped:\n{js}"
    );
    assert!(
        js.contains("globalThis.__widget_default = doubled;"),
        "default export not rewritten:\n{js}"
    );
    assert!(
        !js.contains("export "),
        "raw export keyword remained:\n{js}"
    );
    assert_eq!(
        js.lines().count(),
        src.lines().count(),
        "line count changed:\nsource:\n{src}\noutput:\n{js}"
    );
}

fn bridge(html: &str, data: Value, theme: Value) -> String {
    build_webview_bridge_html(html, &data, &theme)
}

/// The only raw `</script` left in the document must be the bridge terminator.
fn assert_no_script_breakout(out: &str) {
    let closings = out.to_ascii_lowercase().matches("</script").count();
    assert_eq!(
        closings, 1,
        "payload closed the injected script block:\n{out}"
    );
    assert!(
        !out.contains("<!--"),
        "HTML comment opener escaped the JSON:\n{out}"
    );
    // The payload must still round-trip as data, merely escaped.
    assert!(out.contains("window.lightitup="));
}

#[test]
fn bridge_escapes_lowercase_script_breakout_payload() {
    let out = bridge(
        "<html><head></head><body></body></html>",
        json!({ "x": "</script><script>alert(1)</script>" }),
        json!({}),
    );
    assert_no_script_breakout(&out);
    assert!(!out.contains("<script>alert(1)"));
}

#[test]
fn bridge_escapes_uppercase_script_breakout_payload() {
    let out = bridge(
        "<html><head></head><body></body></html>",
        json!({ "x": "</SCRIPT><SCRIPT>alert(1)</SCRIPT>" }),
        json!({}),
    );
    assert_no_script_breakout(&out);
    assert!(!out.to_ascii_lowercase().contains("<script>alert(1)"));
}

#[test]
fn bridge_escapes_theme_breakout_and_comment_payloads() {
    let out = bridge(
        "<html><head></head><body></body></html>",
        json!({ "ok": true }),
        json!({ "x": "<!--</script><script>alert(1)//-->" }),
    );
    assert_no_script_breakout(&out);
}

#[test]
fn bridge_placement_prefers_head_then_body_then_prepend() {
    let with_both = bridge(
        "<html><head><title>t</title></head><body>hi</body></html>",
        json!({}),
        json!({}),
    );
    let shim = with_both.find("window.lightitup").unwrap();
    let head = with_both.find("<head>").unwrap();
    let body = with_both.find("<body>").unwrap();
    assert!(shim > head && shim < body, "bridge not placed in <head>");

    let body_only = bridge("<html><body>hi</body></html>", json!({}), json!({}));
    let shim = body_only.find("window.lightitup").unwrap();
    let body = body_only.find("<body>").unwrap();
    assert!(shim > body, "bridge not placed at the body boundary");

    let bare = bridge("<div>hi</div>", json!({}), json!({}));
    assert!(
        bare.starts_with("<script>window.lightitup="),
        "bridge not prepended"
    );
}

#[test]
fn session_rejects_path_traversal_widget_ids() {
    let root: PathBuf =
        std::env::temp_dir().join(format!("lightitup-t7-webview-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();

    for bad in [
        "../escape",
        "a/b",
        "a\\b",
        "C:\\evil",
        "..",
        ".",
        "",
        "a/../../b",
    ] {
        let result = prepare_webview_session(&root, bad, "<html></html>", &json!({}), &json!({}));
        assert!(result.is_err(), "widget_id {bad:?} escaped confinement");
    }
    // Nothing may have been created outside (or inside) the webview root.
    assert!(
        !root.join("escape").exists(),
        "traversal payload created an escaped directory"
    );

    let ok = prepare_webview_session(
        &root,
        "safe-widget",
        "<html><head></head><body></body></html>",
        &json!({ "cpu": 1 }),
        &json!({}),
    )
    .expect("well-formed widget id should be accepted");
    let expected = root.join("webview2").join("safe-widget").join("index.html");
    assert_eq!(ok.bridge_html_path, expected);
    assert!(expected.is_file());

    let _ = std::fs::remove_dir_all(&root);
}
