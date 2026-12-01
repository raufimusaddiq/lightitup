//! Native Rust conformance suite for the Bend laws in
//! `specs/daemon_security_events/{model,LAWS,PROOF}.bend`.
//!
//! Every test drives the real daemon functions and asserts the same contract
//! the Bend laws state.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use lightitup_daemon::bundle::{
    BUNDLE_FORMAT, BundleFileEntry, LiupBundleArchive, export_liup_bundle, import_liup_bundle,
};
use lightitup_daemon::policy::{PolicyEngine, SecurityPolicyMode, is_localhost_url};
use lightitup_daemon::webhook::handle_webhook_http_request;
use lightitup_protocol::{
    ActionKind, ActionSpec, PermissionSpec, RuntimeKind, SourceSpec, WidgetManifest, WindowConfig,
};
use lightitup_sources::encode_b64;

// ---------------------------------------------------------------------------
// Shared fixtures
// ---------------------------------------------------------------------------

fn widget_dir() -> PathBuf {
    PathBuf::from(r"C:\Widgets\demo")
}

fn manifest(perms: PermissionSpec) -> WidgetManifest {
    WidgetManifest {
        id: "conformance".into(),
        name: "Conformance".into(),
        version: "0.1.0".into(),
        runtime: RuntimeKind::Js,
        entry: "src/widget.tsx".into(),
        groups: vec![],
        window: WindowConfig::default(),
        sources: vec![],
        actions: vec![],
        permissions: perms,
        config_schema: BTreeMap::new(),
    }
}

fn temp_dir(tag: &str) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("lightitup-conformance-{tag}-{nonce}"));
    let _ = fs::remove_dir_all(&dir);
    dir
}

// ---------------------------------------------------------------------------
// 1. PolicyEngine capability lattice
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
enum Scenario {
    FsInsideBundle,
    FsExternal,
    LocalHttp,
    RemoteHttp,
    Shm,
    CommandSource,
    UndeclaredAction,
    DeclaredElevatedAction,
}

fn scenario_allowed(mode: SecurityPolicyMode, scenario: Scenario) -> bool {
    let mut engine = PolicyEngine::new(mode, BTreeMap::new());
    let dir = widget_dir();
    match scenario {
        Scenario::FsInsideBundle => {
            let m = manifest(PermissionSpec::default());
            let src = SourceSpec::Fs {
                id: "notes".into(),
                path: "notes.md".into(),
                parser: "markdown-tasks".into(),
                query: None,
            };
            engine.check_source("conformance", &dir, &m, &src, false).is_ok()
        }
        Scenario::FsExternal => {
            let m = manifest(PermissionSpec::default());
            let src = SourceSpec::Fs {
                id: "outside".into(),
                path: r"C:\secrets\keys.txt".into(),
                parser: "raw".into(),
                query: None,
            };
            engine.check_source("conformance", &dir, &m, &src, false).is_ok()
        }
        Scenario::LocalHttp => {
            let m = manifest(PermissionSpec::default());
            let src = SourceSpec::Http {
                id: "local".into(),
                url: "http://127.0.0.1:11434/api/tags".into(),
                method: "GET".into(),
                headers: BTreeMap::new(),
                interval_ms: 3000,
                parser: None,
            };
            engine.check_source("conformance", &dir, &m, &src, false).is_ok()
        }
        Scenario::RemoteHttp => {
            let m = manifest(PermissionSpec {
                network: vec!["api.example.com".into()],
                ..Default::default()
            });
            let src = SourceSpec::Http {
                id: "remote".into(),
                url: "https://api.example.com/v1".into(),
                method: "GET".into(),
                headers: BTreeMap::new(),
                interval_ms: 3000,
                parser: None,
            };
            engine.check_source("conformance", &dir, &m, &src, false).is_ok()
        }
        Scenario::Shm => {
            let m = manifest(PermissionSpec::default());
            let src = SourceSpec::Shm {
                id: "shm".into(),
                name: "Global\\Secret".into(),
                max_bytes: None,
                interval_ms: 500,
            };
            engine.check_source("conformance", &dir, &m, &src, false).is_ok()
        }
        Scenario::CommandSource => {
            let m = manifest(PermissionSpec::default());
            let src = SourceSpec::Command {
                id: "git".into(),
                cmd: vec!["git".into(), "status".into()],
                interval_ms: 1000,
                parser: "raw".into(),
                streaming: false,
            };
            engine.check_source("conformance", &dir, &m, &src, false).is_ok()
        }
        Scenario::UndeclaredAction => {
            let m = manifest(PermissionSpec {
                actions: vec!["allowed".into()],
                ..Default::default()
            });
            let action = ActionSpec {
                id: "not-listed".into(),
                kind: ActionKind::Builtin {
                    op: "os.lock".into(),
                },
                params: BTreeMap::new(),
            };
            engine
                .check_action("conformance", &dir, &m, &action, false)
                .is_ok()
        }
        Scenario::DeclaredElevatedAction => {
            let m = manifest(PermissionSpec {
                actions: vec!["lock".into()],
                ..Default::default()
            });
            let action = ActionSpec {
                id: "lock".into(),
                kind: ActionKind::Builtin {
                    op: "os.lock".into(),
                },
                params: BTreeMap::new(),
            };
            engine
                .check_action("conformance", &dir, &m, &action, false)
                .is_ok()
        }
    }
}

#[test]
fn policy_mode_lattice_is_monotone_strict_le_balanced_le_dev() {
    let scenarios = [
        Scenario::FsInsideBundle,
        Scenario::FsExternal,
        Scenario::LocalHttp,
        Scenario::RemoteHttp,
        Scenario::Shm,
        Scenario::CommandSource,
        Scenario::UndeclaredAction,
        Scenario::DeclaredElevatedAction,
    ];
    for scenario in scenarios {
        let strict = scenario_allowed(SecurityPolicyMode::Strict, scenario);
        let balanced = scenario_allowed(SecurityPolicyMode::Balanced, scenario);
        let dev = scenario_allowed(SecurityPolicyMode::Dev, scenario);
        assert!(
            !strict || balanced,
            "Strict permitted {scenario:?} but Balanced did not"
        );
        assert!(
            !balanced || dev,
            "Balanced permitted {scenario:?} but Dev did not"
        );
    }
}

#[test]
fn dev_bypasses_manifest_action_whitelist_consistently() {
    // Regression: Dev is fully permissive and must not keep the manifest
    // `permissions.actions` gate that Strict/Balanced apply.
    assert!(!scenario_allowed(
        SecurityPolicyMode::Balanced,
        Scenario::UndeclaredAction
    ));
    assert!(!scenario_allowed(
        SecurityPolicyMode::Strict,
        Scenario::UndeclaredAction
    ));
    assert!(scenario_allowed(
        SecurityPolicyMode::Dev,
        Scenario::UndeclaredAction
    ));
}

#[test]
fn grant_approval_is_idempotent_monotone_and_widget_isolated() {
    let mut engine = PolicyEngine::new(SecurityPolicyMode::Balanced, BTreeMap::new());
    engine.approve("w1", "network:api.example.com");
    engine.approve("w1", "network:api.example.com");
    assert_eq!(engine.total_grants(), 1, "re-approving must be idempotent");

    engine.approve("w2", "fs_read:C:\\keys.txt");
    assert_eq!(engine.total_grants(), 2);
    let exported = engine.export_grants();
    assert_eq!(
        exported.get("w1"),
        Some(&vec!["network:api.example.com".to_string()])
    );
    assert_eq!(
        exported.get("w2"),
        Some(&vec!["fs_read:C:\\keys.txt".to_string()])
    );

    // Export/reload round-trips the entitlement set.
    let reloaded = PolicyEngine::new(SecurityPolicyMode::Balanced, exported);
    assert_eq!(reloaded.total_grants(), 2);
}

#[test]
fn strict_loopback_host_validation_rejects_authority_suffixes() {
    for good in [
        "http://localhost",
        "http://localhost:7777",
        "http://localhost:7777/api?x=1",
        "http://127.0.0.1",
        "http://127.0.0.1:7777/push/ci",
        "http://[::1]:7777/",
        "ws://127.0.0.1:7777/socket",
        "wss://localhost:7777/",
    ] {
        assert!(is_localhost_url(good), "expected loopback authority: {good}");
    }
    for bad in [
        "http://localhost.attacker.com",
        "http://localhost.attacker.com:7777",
        "http://127.0.0.1.attacker.com",
        "http://127.0.0.1.nip.io:7777",
        "http://[::1].attacker.com",
        "http://[::1]evil.com",
        "http://[::1",
        "http://evil.com\\@localhost",
        "http://localhost\\evil.com",
        "http://localhost:evil.com",
        "http://localhost:70000",
        "http://localhost:",
        "http://user@localhost:7777",
        "http://notlocalhost",
        "https://evil.example",
        "http://evil.example/?redirect=http://127.0.0.1",
        "localhost",
        "javascript://localhost",
        "ftp://localhost",
    ] {
        assert!(!is_localhost_url(bad), "must reject non-loopback authority: {bad}");
    }
}

// ---------------------------------------------------------------------------
// 2. Webhook HTTP & loopback Origin state machine
// ---------------------------------------------------------------------------

const TOKEN: &str = "conformance-token";

fn request(method: &str, path: &str, headers: &[(&str, &str)], body: &str) -> String {
    let mut raw = format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\n");
    for (k, v) in headers {
        raw.push_str(&format!("{k}: {v}\r\n"));
    }
    raw.push_str("\r\n");
    raw.push_str(body);
    raw
}

fn auth_header() -> (&'static str, &'static str) {
    ("Authorization", "Bearer conformance-token")
}

#[test]
fn webhook_emits_push_exactly_on_200_ok() {
    let cases = [
        request("POST", "/push/ci", &[], ""),
        request(
            "POST",
            "/push/ci",
            &[("Origin", "https://evil.example")],
            "{}",
        ),
        request(
            "POST",
            "/push/ci",
            &[("Origin", "http://127.0.0.1:7777")],
            "{}",
        ),
        request(
            "GET",
            "/push/ci",
            &[("Origin", "http://127.0.0.1:7777"), ("Authorization", "Bearer conformance-token")],
            "",
        ),
        request(
            "POST",
            "/nope",
            &[("Origin", "http://127.0.0.1:7777"), ("Authorization", "Bearer conformance-token")],
            "{}",
        ),
        request(
            "POST",
            "/push/ci",
            &[("Origin", "http://127.0.0.1:7777"), ("Authorization", "Bearer conformance-token")],
            "not-json",
        ),
        request(
            "POST",
            "/push/ci?ttlMs=5000",
            &[("Origin", "http://127.0.0.1:7777"), ("Authorization", "Bearer conformance-token")],
            r#"{"state":"passing"}"#,
        ),
    ];
    for raw in cases {
        let (status, _, push) = handle_webhook_http_request(&raw, TOKEN);
        assert_eq!(
            status == "200 OK",
            push.is_some(),
            "WebhookPush must exist iff status is 200 OK (status={status})"
        );
    }
}

#[test]
fn webhook_precedence_is_exact() {
    let (auth_k, auth_v) = auth_header();
    let local = ("Origin", "http://127.0.0.1:7777");

    // malformed HTTP (no header terminator) -> 400, before everything else.
    let raw = "POST /push/ci HTTP/1.1\r\nAuthorization: Bearer conformance-token";
    assert_eq!(handle_webhook_http_request(raw, TOKEN).0, "400 Bad Request");

    // bad Origin -> 403 even with missing auth and wrong method.
    let raw = request(
        "GET",
        "/nope",
        &[("Origin", "http://127.0.0.1.attacker.com")],
        "not-json",
    );
    let (status, _, push) = handle_webhook_http_request(&raw, TOKEN);
    assert_eq!(status, "403 Forbidden");
    assert!(push.is_none());

    // missing auth -> 401 ahead of method/path/JSON.
    let raw = request("GET", "/nope", &[("Origin", local.1)], "not-json");
    assert_eq!(handle_webhook_http_request(&raw, TOKEN).0, "401 Unauthorized");

    // non-POST -> 405 ahead of path/JSON.
    let raw = request("GET", "/nope", &[local, auth_header()], "not-json");
    assert_eq!(
        handle_webhook_http_request(&raw, TOKEN).0,
        "405 Method Not Allowed"
    );

    // bad path -> 404 ahead of JSON.
    let raw = request(
        "POST",
        "/nope",
        &[local, (auth_k, auth_v)],
        "not-json",
    );
    assert_eq!(handle_webhook_http_request(&raw, TOKEN).0, "404 Not Found");

    // bad JSON -> 400 once everything else passed.
    let raw = request(
        "POST",
        "/push/ci",
        &[local, (auth_k, auth_v)],
        "not-json",
    );
    assert_eq!(handle_webhook_http_request(&raw, TOKEN).0, "400 Bad Request");
}

#[test]
fn webhook_rejects_lookalike_loopback_origins() {
    let (auth_k, auth_v) = auth_header();
    for origin in [
        "http://localhost.attacker.com",
        "http://localhost.attacker.com:7777",
        "http://127.0.0.1.attacker.com",
        "http://127.0.0.1.evil:9999",
        "https://evil.example",
        "http://[::1].attacker.com",
        "http://[::1]evil.com",
        "http://[::1",
        "http://evil.com\\@localhost",
        "http://localhost:evil.com",
        "http://localhost:7777/path",
        "http://localhost:7777?x=1",
        "http://localhost:7777#frag",
        "http://user@localhost:7777",
        "javascript://localhost",
        "localhost",
    ] {
        let raw = request(
            "POST",
            "/push/ci",
            &[("Origin", origin), (auth_k, auth_v)],
            r#"{"ok":true}"#,
        );
        let (status, _, push) = handle_webhook_http_request(&raw, TOKEN);
        assert_eq!(status, "403 Forbidden", "origin {origin} must be rejected");
        assert!(push.is_none());
    }
    for origin in [
        "http://localhost:7777",
        "http://127.0.0.1:8080",
        "http://[::1]:9000",
        "https://localhost:7777",
    ] {
        let raw = request(
            "POST",
            "/push/ci",
            &[("Origin", origin), (auth_k, auth_v)],
            r#"{"ok":true}"#,
        );
        assert_eq!(
            handle_webhook_http_request(&raw, TOKEN).0,
            "200 OK",
            "origin {origin} should be accepted"
        );
    }
}

#[test]
fn webhook_accepts_valid_push_without_origin_header_and_parses_ttl() {
    let (auth_k, auth_v) = auth_header();
    let raw = request(
        "POST",
        "/push/ci.build?ttl_ms=2500",
        &[(auth_k, auth_v)],
        r#"{"state":"passing"}"#,
    );
    let (status, _, push) = handle_webhook_http_request(&raw, TOKEN);
    assert_eq!(status, "200 OK");
    let push = push.expect("valid push");
    assert_eq!(push.topic, "ci.build");
    assert_eq!(push.ttl_ms, Some(2500));
    assert_eq!(push.data["state"], "passing");
}

// ---------------------------------------------------------------------------
// 3. Bundle path confinement & import atomicity
// ---------------------------------------------------------------------------

fn write_widget(dir: &Path) {
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(
        dir.join("widget.toml"),
        "id = \"conformance\"\nname = \"Conformance\"\nentry = \"src/widget.json\"\nruntime = \"declarative\"\n",
    )
    .unwrap();
    fs::write(dir.join("src/widget.json"), r#"{"kind":"Box"}"#).unwrap();
}

fn archive(files: Vec<(&str, Vec<u8>)>) -> LiupBundleArchive {
    LiupBundleArchive {
        format: BUNDLE_FORMAT.to_string(),
        id: "conformance".into(),
        name: "Conformance".into(),
        version: "0.1.0".into(),
        files: files
            .into_iter()
            .map(|(path, bytes)| BundleFileEntry {
                path: path.to_string(),
                content_base64: encode_b64(&bytes),
            })
            .collect(),
    }
}

#[test]
fn bundle_round_trips_export_and_import() {
    let base = temp_dir("roundtrip");
    let src = base.join("src");
    let dst = base.join("dst");
    let file = base.join("widget.liup");
    write_widget(&src);

    let exported = export_liup_bundle(&src, &file).expect("export");
    assert_eq!(exported.id, "conformance");
    assert!(exported.file_count >= 2);

    let imported = import_liup_bundle(&file, &dst).expect("import");
    assert_eq!(imported.id, "conformance");
    assert!(dst.join("widget.toml").is_file());
    assert!(dst.join("src/widget.json").is_file());

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn bundle_rejects_every_unsafe_relative_path() {
    let base = temp_dir("unsafe-paths");
    let cases = [
        "../escape.txt",
        "a/../escape.txt",
        "/abs.txt",
        "\\abs.txt",
        "C:/evil.txt",
        "C:\\evil.txt",
        "",
        ".",
        "./",
    ];
    for (i, path) in cases.iter().enumerate() {
        let archive_path = base.join(format!("bad-{i}.liup"));
        fs::create_dir_all(&base).unwrap();
        fs::write(
            &archive_path,
            serde_json::to_vec(&archive(vec![(path, b"pwn".to_vec())])).unwrap(),
        )
        .unwrap();
        let dest = base.join(format!("dest-{i}"));
        let err = import_liup_bundle(&archive_path, &dest)
            .expect_err(&format!("path {path:?} must be rejected"));
        let msg = err.to_string();
        assert!(
            msg.contains("unsafe path") || msg.contains("empty path"),
            "unexpected rejection for {path:?}: {msg}"
        );
        assert!(!dest.exists(), "rejected archive {path:?} must write nothing");
    }
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn bundle_import_is_atomic_when_any_entry_is_unsafe() {
    let base = temp_dir("atomic");
    fs::create_dir_all(&base).unwrap();
    let file = base.join("mixed.liup");
    fs::write(
        &file,
        serde_json::to_vec(&archive(vec![
            ("ok.txt", b"safe".to_vec()),
            ("../escape.txt", b"pwn".to_vec()),
            ("also-ok.txt", b"safe".to_vec()),
        ]))
        .unwrap(),
    )
    .unwrap();
    let dest = base.join("dest");
    let err = import_liup_bundle(&file, &dest).expect_err("mixed archive must fail");
    assert!(err.to_string().contains("unsafe path"));
    assert!(!dest.join("ok.txt").exists(), "no partial extraction allowed");
    assert!(!dest.join("also-ok.txt").exists());
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn bundle_import_rejects_oversized_entries_and_writes_nothing() {
    let base = temp_dir("oversize-import");
    fs::create_dir_all(&base).unwrap();
    let file = base.join("big.liup");
    let big = vec![0u8; 4 * 1024 * 1024 + 1];
    // A perfectly valid entry before the oversized one must not be written:
    // import validation is atomic across the whole archive.
    fs::write(
        &file,
        serde_json::to_vec(&archive(vec![
            ("ok.txt", b"safe".to_vec()),
            ("big.bin", big),
        ]))
        .unwrap(),
    )
    .unwrap();
    let dest = base.join("dest");
    let err = import_liup_bundle(&file, &dest).expect_err("oversized entry must fail");
    assert!(err.to_string().contains("exceeds"), "got: {err}");
    assert!(!dest.exists(), "rejected archive must write nothing");
    assert!(!dest.join("ok.txt").exists());
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn bundle_export_rejects_oversized_files() {
    let base = temp_dir("oversize-export");
    let src = base.join("src");
    write_widget(&src);
    fs::write(src.join("big.bin"), vec![0u8; 4 * 1024 * 1024 + 1]).unwrap();
    let err = export_liup_bundle(&src, &base.join("out.liup")).expect_err("oversized export");
    assert!(err.to_string().contains("exceeds"), "got: {err}");
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn bundle_export_and_import_agree_on_entry_acceptance() {
    // Both sides use the same path validator and 4 MB entry limit; verify the
    // export path rejects exactly the size the import path rejects.
    let base = temp_dir("agree");
    let src = base.join("src");
    write_widget(&src);
    let oversized = vec![b'x'; 4 * 1024 * 1024 + 1];
    fs::write(src.join("big.bin"), &oversized).unwrap();
    assert!(export_liup_bundle(&src, &base.join("out.liup")).is_err());

    let file = base.join("big-import.liup");
    fs::write(
        &file,
        serde_json::to_vec(&archive(vec![("big.bin", oversized)])).unwrap(),
    )
    .unwrap();
    assert!(import_liup_bundle(&file, &base.join("dst")).is_err());
    let _ = fs::remove_dir_all(&base);
}
