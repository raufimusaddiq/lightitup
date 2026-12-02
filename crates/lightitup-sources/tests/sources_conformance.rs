//! Native Windows conformance tests mirroring the Bend laws in
//! `specs/sources_dsp_bus/LAWS.bend`.

use std::f32::consts::PI;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use lightitup_protocol::{SourceStatus, TopicEnvelope};
use lightitup_sources::{
    SecretVault, TopicBus, compute_fft_bands, execute_action, read_fs_source,
};
use serde_json::{Value, json};

fn envelope(topic: &str, data: Value) -> TopicEnvelope {
    TopicEnvelope {
        topic: topic.into(),
        status: SourceStatus::Ok,
        updated_at_ms: 1,
        latency_ms: 0,
        data,
        error: None,
    }
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "lightitup-conformance-{name}-{}-{:?}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

// ---------------------------------------------------------------------------
// TopicBus state machine
// ---------------------------------------------------------------------------

#[test]
fn bus_get_data_matches_snapshot_for_every_topic() {
    let mut bus = TopicBus::new();
    bus.publish(envelope("a", json!({"v": 1})));
    bus.publish(envelope("b", json!({"v": 2})));
    bus.set_mock("a", json!({"v": 99}));

    for topic in ["a", "b", "missing"] {
        assert_eq!(
            bus.get_data(topic),
            bus.snapshot_data_map().get(topic),
            "get_data and snapshot disagree for `{topic}`"
        );
    }
}

#[test]
fn bus_mock_shadows_live_without_destroying_it() {
    let mut bus = TopicBus::new();
    bus.publish(envelope("t", json!({"v": "live"})));
    bus.set_mock("t", json!({"v": "mock"}));

    assert_eq!(bus.get_data("t"), Some(&json!({"v": "mock"})));
    // Live entry is still present behind the mock.
    assert!(bus.snapshot_data_map().get("t") == Some(&json!({"v": "mock"})));

    bus.clear_mock("t");
    assert_eq!(bus.get_data("t"), Some(&json!({"v": "live"})));
}

#[test]
fn bus_publish_clears_ttl() {
    let mut bus = TopicBus::new();
    bus.publish_with_ttl(envelope("t", json!({"v": 1})), Some(5));
    std::thread::sleep(Duration::from_millis(20));

    bus.publish(envelope("t", json!({"v": 2})));
    assert!(bus.prune_expired().is_empty());
    assert_eq!(bus.get_data("t"), Some(&json!({"v": 2})));
}

#[test]
fn bus_publish_with_ttl_zero_clears_ttl() {
    let mut bus = TopicBus::new();
    bus.publish_with_ttl(envelope("t", json!({"v": 1})), Some(5));
    std::thread::sleep(Duration::from_millis(20));

    bus.publish_with_ttl(envelope("t", json!({"v": 2})), Some(0));
    assert!(bus.prune_expired().is_empty());
    assert_eq!(bus.get_data("t"), Some(&json!({"v": 2})));
}

#[test]
fn bus_prune_removes_only_expired_live_entries_and_never_mocks() {
    let mut bus = TopicBus::new();
    bus.publish_with_ttl(envelope("short", json!({"v": 1})), Some(5));
    bus.publish_with_ttl(envelope("long", json!({"v": 2})), Some(60_000));
    bus.publish(envelope("plain", json!({"v": 3})));
    bus.set_mock("short", json!({"v": "mock"}));

    std::thread::sleep(Duration::from_millis(20));
    let expired = bus.prune_expired();

    assert_eq!(expired, vec!["short".to_string()]);
    // Expanded live entry is gone, but the mock is untouched.
    assert_eq!(bus.get_data("short"), Some(&json!({"v": "mock"})));
    bus.clear_mock("short");
    assert_eq!(bus.get_data("short"), None);
    // Non-expired and ttl-free topics survive.
    assert_eq!(bus.get_data("long"), Some(&json!({"v": 2})));
    assert_eq!(bus.get_data("plain"), Some(&json!({"v": 3})));
}

#[test]
fn bus_ttl_u64_max_does_not_panic() {
    let mut bus = TopicBus::new();
    bus.publish_with_ttl(envelope("huge", json!({"v": 1})), Some(u64::MAX));
    assert!(bus.prune_expired().is_empty());
    assert_eq!(bus.get_data("huge"), Some(&json!({"v": 1})));
}

#[test]
fn bus_per_topic_isolation() {
    let mut bus = TopicBus::new();
    bus.publish(envelope("a", json!({"v": 1})));
    bus.publish(envelope("b", json!({"v": 2})));

    bus.publish(envelope("a", json!({"v": 10})));
    bus.set_mock("a", json!({"v": 100}));
    assert_eq!(bus.get_data("b"), Some(&json!({"v": 2})));

    let expired = bus.prune_expired();
    assert!(expired.is_empty());
    assert_eq!(bus.get_data("a"), Some(&json!({"v": 100})));
    assert_eq!(bus.get_data("b"), Some(&json!({"v": 2})));
}

// ---------------------------------------------------------------------------
// Markdown tasks: parse invariants + toggle involution
// ---------------------------------------------------------------------------

#[test]
fn markdown_parse_count_and_line_invariants() {
    let dir = temp_dir("md-parse");
    let file = dir.join("tasks.md");
    fs::write(
        &file,
        "# Heading\n- [x] done\nnotes\n  - [ ] nested\n* [X] star\n- [ ] last\n",
    )
    .unwrap();

    let env = read_fs_source("todos", "tasks.md", "markdown-tasks", Some(&dir));
    assert_eq!(env.status, SourceStatus::Ok);
    let items = env.data["items"].as_array().unwrap();
    let total = env.data["total"].as_u64().unwrap();
    let completed = env.data["completed"].as_u64().unwrap();
    let remaining = env.data["remaining"].as_u64().unwrap();

    assert_eq!(total as usize, items.len());
    assert_eq!(completed + remaining, total);
    assert_eq!(completed, 2);
    assert_eq!(remaining, 2);

    let mut prev = 0u64;
    for item in items {
        let line = item["line"].as_u64().unwrap();
        assert!(line > prev, "line numbers must be strictly increasing");
        prev = line;
    }
    assert_eq!(env.data["items"][1]["text"], "nested");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn markdown_toggle_involution_preserves_every_other_line() {
    let dir = temp_dir("md-toggle");
    let file = dir.join("tasks.md");
    let original = "# Tasks\n- [ ] first\n\t- [ ] tabbed\n- [x] done\n";
    fs::write(&file, original).unwrap();

    let spec = lightitup_protocol::ActionSpec {
        id: "toggle".into(),
        kind: lightitup_protocol::ActionKind::Fs {
            op: "toggle_markdown_task".into(),
            path: "tasks.md".into(),
        },
        params: Default::default(),
    };

    let before = read_fs_source("todos", "tasks.md", "markdown-tasks", Some(&dir));
    let completed_before = before.data["completed"].as_u64().unwrap();

    let r1 = execute_action(&spec, &json!({"line": 3}), Some(&dir), None).unwrap();
    assert_eq!(r1["checked"], true);
    let after_one = fs::read_to_string(&file).unwrap();
    let one = read_fs_source("todos", "tasks.md", "markdown-tasks", Some(&dir));
    assert_eq!(
        one.data["completed"].as_u64().unwrap(),
        completed_before + 1
    );
    // Indentation preserved, all other lines untouched.
    assert!(after_one.contains("\t- [x] tabbed"));
    let changed_lines: Vec<(&str, &str)> = original
        .lines()
        .zip(after_one.lines())
        .filter(|(a, b)| a != b)
        .collect();
    assert_eq!(changed_lines.len(), 1);

    let r2 = execute_action(&spec, &json!({"line": 3}), Some(&dir), None).unwrap();
    assert_eq!(r2["checked"], false);
    assert_eq!(fs::read_to_string(&file).unwrap(), original);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn markdown_toggle_rejects_non_task_lines() {
    let dir = temp_dir("md-reject");
    let file = dir.join("tasks.md");
    fs::write(&file, "# Tasks\nnot a task\n").unwrap();

    let spec = lightitup_protocol::ActionSpec {
        id: "toggle".into(),
        kind: lightitup_protocol::ActionKind::Fs {
            op: "toggle_markdown_task".into(),
            path: "tasks.md".into(),
        },
        params: Default::default(),
    };
    assert!(execute_action(&spec, &json!({"line": 2}), Some(&dir), None).is_err());
    assert!(execute_action(&spec, &json!({"line": 99}), Some(&dir), None).is_err());

    let _ = fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------------------
// Single-pass interpolation
// ---------------------------------------------------------------------------

#[test]
fn secret_interpolation_is_single_pass_identity_and_clean_on_missing() {
    let dir = temp_dir("vault");
    let vault = SecretVault::in_dir(&dir);

    vault.set("A", "alpha").unwrap();
    vault.set("NESTED", "${secret:A} {{other}}").unwrap();

    assert_eq!(
        vault.interpolate("Bearer ${secret:A}").unwrap(),
        "Bearer alpha"
    );
    // A replacement value that *contains* placeholder syntax is not rescanned.
    assert_eq!(
        vault.interpolate("${secret:NESTED}").unwrap(),
        "${secret:A} {{other}}"
    );
    // No placeholder => exact identity.
    assert_eq!(
        vault.interpolate("plain {{param}} text").unwrap(),
        "plain {{param}} text"
    );
    // Missing key is a clean error, not a panic.
    assert!(vault.interpolate("${secret:MISSING}").is_err());

    let _ = fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------------------
// Audio FFT band bounds
// ---------------------------------------------------------------------------

fn assert_bands_valid(bands: &[f32], expected_len: usize) {
    assert_eq!(bands.len(), expected_len);
    for &b in bands {
        assert!(b.is_finite(), "band {b} is not finite");
        assert!((0.0..=1.0).contains(&b), "band {b} outside [0,1]");
    }
}

#[test]
fn fft_output_length_and_range_for_every_band_count() {
    let signal: Vec<f32> = (0..600)
        .map(|i| (2.0 * PI * 40.0 * i as f32 / 48_000.0).sin() * 0.8)
        .collect();
    for requested in [0usize, 1, 2, 7, 16, 33] {
        let bands = compute_fft_bands(&signal, requested);
        assert_bands_valid(&bands, requested.max(1));
    }
}

#[test]
fn fft_silence_yields_zero_bands() {
    for bands in [
        compute_fft_bands(&[], 8),
        compute_fft_bands(&[0.0; 512], 8),
        compute_fft_bands(&[0.0; 3], 8),
    ] {
        assert!(bands.iter().all(|b| *b == 0.0));
    }
}

#[test]
fn fft_lowest_non_dc_bin_lands_in_band_zero() {
    // 512-point tone at exactly bin 1 => lowest non-DC bin lives in mags[0].
    let tone: Vec<f32> = (0..512)
        .map(|i| (2.0 * PI * 1.0 * i as f32 / 512.0).sin())
        .collect();
    let bands = compute_fft_bands(&tone, 16);
    assert_bands_valid(&bands, 16);
    let max_band = bands.iter().copied().fold(0.0f32, f32::max);
    assert_eq!(
        bands[0], max_band,
        "bin-1 energy must reach band 0 at full strength: {bands:?}"
    );
    assert!(bands[0] > 0.5, "band 0 should carry the tone: {bands:?}");
}

#[test]
fn fft_excludes_dc_bin_zero() {
    // A constant signal is pure DC (FFT bin 0). Were bin 0 aggregated, the
    // Hann-windowed DC magnitude would saturate band 0 to 1.0; skipping bin 0
    // leaves only the window's much smaller bin-1 sidelobe.
    let dc = vec![1.0f32; 512];
    for requested in [1usize, 8, 16] {
        let bands = compute_fft_bands(&dc, requested);
        assert!(
            bands[0] < 0.9,
            "DC bin 0 must be excluded from band 0: {bands:?}"
        );
    }
}

#[test]
fn fft_non_finite_samples_stay_finite() {
    let samples = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.5, -0.5, 0.25];
    let bands = compute_fft_bands(&samples, 8);
    assert_bands_valid(&bands, 8);
}
