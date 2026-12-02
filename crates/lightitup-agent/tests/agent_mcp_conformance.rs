//! Conformance tests for `handle_mcp_message`, the MCP HTTP loopback
//! Origin/auth gate, and the Codemode Levenshtein suggestion metric.

use lightitup_agent::codemode::{CodemodeConfig, execute_codemode};
use lightitup_agent::mcp::{
    HttpGate, McpServerConfig, check_mcp_http_request, handle_mcp_message,
    is_loopback_http_origin,
};
use serde_json::{Value, json};

const SAFE_METHODS: [&str; 5] = [
    "initialize",
    "ping",
    "tools/list",
    "prompts/list",
    "no/such-method",
];

fn response(method: &str, id: Value) -> Value {
    handle_mcp_message(
        &json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": {} }),
        &McpServerConfig::default(),
    )
    .unwrap_or_else(|| panic!("request `{method}` with id must produce a response"))
}

#[test]
fn notifications_without_id_never_respond() {
    for method in SAFE_METHODS.iter().chain(["notifications/initialized"].iter()) {
        let msg = json!({ "jsonrpc": "2.0", "method": method, "params": {} });
        assert!(
            handle_mcp_message(&msg, &McpServerConfig::default()).is_none(),
            "notification `{method}` must not produce a response"
        );
    }
}

#[test]
fn requests_echo_the_exact_id() {
    let ids = [json!(0), json!(1), json!(-42), json!("req-1"), json!(2.5)];
    for method in SAFE_METHODS {
        for id in &ids {
            assert_eq!(&response(method, id.clone())["id"], id);
        }
    }
}

#[test]
fn notification_method_with_id_is_answered() {
    // Regression: `notifications/*` used to short-circuit on the method name
    // even when the message carried an id, silently dropping the response.
    let resp = response("notifications/initialized", json!(7));
    assert_eq!(resp["id"], json!(7));
    assert_eq!(resp["error"]["code"], json!(-32601));
}

#[test]
fn unknown_method_is_method_not_found() {
    let resp = response("no/such-method", json!("x"));
    assert_eq!(resp["error"]["code"], json!(-32601));
}

#[test]
fn every_response_declares_jsonrpc_2() {
    for method in SAFE_METHODS {
        assert_eq!(response(method, json!(1))["jsonrpc"], json!("2.0"));
    }
    // Error responses, too.
    assert_eq!(response("no/such-method", json!(1))["jsonrpc"], json!("2.0"));
}

#[test]
fn loopback_origins_are_accepted() {
    for origin in [
        "http://localhost",
        "http://127.0.0.1",
        "http://[::1]",
        "https://localhost",
        "https://127.0.0.1",
        "https://[::1]",
        "http://localhost:8080",
        "http://127.0.0.1:1",
        "https://127.0.0.1:3000",
        "http://[::1]:65535",
    ] {
        assert!(is_loopback_http_origin(origin), "`{origin}` must be accepted");
    }
}

#[test]
fn origin_bypass_payloads_are_rejected() {
    for origin in [
        // suffix / subdomain lookalikes
        "http://localhost.attacker.com",
        "http://127.0.0.1.attacker.com",
        "http://[::1].attacker.com",
        "http://localhost.evil",
        // malformed IPv6
        "http://[::1",
        "http://[::1]evil",
        // userinfo / backslash confusion
        "http://evil.com\\@localhost",
        "http://user@localhost",
        "http://evil.com@localhost",
        // non-numeric / overflowing ports
        "http://localhost:evil.com",
        "http://localhost:",
        "http://localhost:65536",
        "http://localhost:+80",
        // non-http schemes
        "javascript://localhost",
        "ftp://localhost",
        "file://localhost",
        // path, query, fragment
        "http://localhost/",
        "http://localhost/mcp",
        "http://localhost?x=1",
        "http://localhost#frag",
        // empty / missing authority
        "",
        "http://",
        "localhost",
    ] {
        assert!(!is_loopback_http_origin(origin), "`{origin}` must be rejected");
    }
}

#[test]
fn http_gate_requires_origin_and_bearer_token() {
    let token = "s3cret";
    let allow = "POST /mcp HTTP/1.1\r\nOrigin: http://localhost\r\nAuthorization: Bearer s3cret\r\n";
    assert_eq!(check_mcp_http_request(allow, token), HttpGate::Allow);

    let missing = "POST /mcp HTTP/1.1\r\nOrigin: http://localhost\r\n";
    assert_eq!(check_mcp_http_request(missing, token), HttpGate::Unauthorized);

    let wrong = "POST /mcp HTTP/1.1\r\nOrigin: http://localhost\r\nAuthorization: Bearer nope\r\n";
    assert_eq!(check_mcp_http_request(wrong, token), HttpGate::Unauthorized);

    let bad_origin = "POST /mcp HTTP/1.1\r\nOrigin: http://localhost.attacker.com\r\nAuthorization: Bearer s3cret\r\n";
    assert_eq!(
        check_mcp_http_request(bad_origin, token),
        HttpGate::ForbiddenOrigin
    );

    // A bad Origin is rejected before the token check runs.
    let both_bad = "POST /mcp HTTP/1.1\r\nOrigin: http://127.0.0.1.attacker.com\r\n";
    assert_eq!(
        check_mcp_http_request(both_bad, token),
        HttpGate::ForbiddenOrigin
    );

    // Non-browser clients (no Origin header) still need the token.
    let no_origin = "POST /mcp HTTP/1.1\r\nAuthorization: Bearer s3cret\r\n";
    assert_eq!(check_mcp_http_request(no_origin, token), HttpGate::Allow);
}

#[test]
fn codemode_levenshtein_metric_and_suggestion_threshold() {
    let script = r#"
const strs = ["", "a", "b", "ab", "abc", "kitten", "sitting", "engine.widgets.lst"];
const checks = {};
checks.identity = strs.every((s) => __levenshtein(s, s) === 0);
checks.positive = strs.every((a, i) =>
  strs.every((b, j) => i === j || __levenshtein(a, b) > 0));
checks.symmetric = strs.every((a) =>
  strs.every((b) => __levenshtein(a, b) === __levenshtein(b, a)));
checks.triangle = strs.every((a) =>
  strs.every((b) =>
    strs.every((c) =>
      __levenshtein(a, c) <= __levenshtein(a, b) + __levenshtein(b, c))));
checks.known = __levenshtein("kitten", "sitting") === 3;
checks.suggestExact = __suggest("widgets", ["context", "widgets"]) === "widgets";
checks.suggestTypo = __suggest("widgtes", ["widgets"]) === "widgets";
checks.suggestThreshold3 = __suggest("abcd", ["a"]) === "a";
checks.suggestBeyond3 = __suggest("abcde", ["a"]) === null;
checks.suggestFar = __suggest("zzzzzzzzzz", ["widgets"]) === null;

let near = "";
try { engine.widgets.lst; } catch (e) { near = e.message; }
let far = "";
try { engine.widgets.zzzzzzzz; } catch (e) { far = e.message; }
checks.nearHint = near.indexOf("did you mean engine.widgets.list") >= 0;
checks.farHint = far.indexOf("did you mean") < 0;
return checks;
"#;
    let out = execute_codemode(script, &CodemodeConfig::default()).expect("codemode runs");
    let checks = out.result.as_object().expect("object of checks");
    for (name, value) in checks {
        assert_eq!(value, &Value::Bool(true), "codemode check `{name}` failed");
    }
}
