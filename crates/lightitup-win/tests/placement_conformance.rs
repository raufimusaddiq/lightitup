//! Native Windows conformance tests for the window-placement functions, derived
//! from the universally-quantified Bend laws in `specs/window_placement/LAWS.bend`.

use lightitup_protocol::{
    Anchor, CoordSpec, MonitorInfo, MonitorTarget, Rect, WindowConfig,
};
use lightitup_win::{
    clamp_to_rect, is_target_monitor_connected, resolve_coord, resolve_widget_rect,
    select_monitor, snap_rect_to_edges,
};

fn rect(x: i32, y: i32, width: i32, height: i32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

fn monitor(index: usize, id: &str, is_primary: bool, work_area: Rect) -> MonitorInfo {
    MonitorInfo {
        index,
        id: id.to_string(),
        name: id.to_string(),
        is_primary,
        bounds: work_area.clone(),
        work_area,
        dpi_x: 96,
        dpi_y: 96,
        scale_factor: 1.0,
    }
}

fn monitors() -> Vec<MonitorInfo> {
    vec![
        monitor(0, r"\\.\DISPLAY1", false, rect(0, 0, 1920, 1080)),
        monitor(1, r"\\.\DISPLAY2", true, rect(1920, 0, 1280, 1024)),
    ]
}

const ALL_ANCHORS: [Anchor; 9] = [
    Anchor::TopLeft,
    Anchor::Top,
    Anchor::TopRight,
    Anchor::Left,
    Anchor::Center,
    Anchor::Right,
    Anchor::BottomLeft,
    Anchor::Bottom,
    Anchor::BottomRight,
];

// ---------------------------------------------------------------------------
// resolve_coord
// ---------------------------------------------------------------------------

#[test]
fn resolve_coord_resolves_px_percent_and_px_suffix() {
    assert_eq!(resolve_coord(&CoordSpec::Px(42.0), 1920.0), 42.0);
    assert_eq!(resolve_coord(&CoordSpec::Expr("50%".into()), 1920.0), 960.0);
    assert_eq!(resolve_coord(&CoordSpec::Expr("100%".into()), 1920.0), 1920.0);
    assert_eq!(
        resolve_coord(&CoordSpec::Expr("-10%".into()), 1000.0),
        -100.0
    );
    assert_eq!(resolve_coord(&CoordSpec::Expr("24px".into()), 1000.0), 24.0);
    assert_eq!(resolve_coord(&CoordSpec::Expr("-24 px".into()), 1000.0), -24.0);
    assert_eq!(resolve_coord(&CoordSpec::Expr("garbage".into()), 1000.0), 0.0);
    assert_eq!(resolve_coord(&CoordSpec::Expr("".into()), 1000.0), 0.0);
}

#[test]
fn resolve_coord_is_total_and_finite_at_nan_inf_and_extremes() {
    // A single non-finite coordinate poisons every downstream anchor/geometry
    // computation, so resolution must always yield a finite number.
    for span in [0.0_f32, 1.0, 1920.0, f32::MAX, f32::MIN, -1000.0] {
        for spec in [
            CoordSpec::Px(f32::NAN),
            CoordSpec::Px(f32::INFINITY),
            CoordSpec::Px(f32::NEG_INFINITY),
            CoordSpec::Px(f32::MAX),
            CoordSpec::Px(f32::MIN),
            CoordSpec::Expr("NaN".into()),
            CoordSpec::Expr("NaN%".into()),
            CoordSpec::Expr("inf".into()),
            CoordSpec::Expr("-inf%".into()),
            CoordSpec::Expr("infinitypx".into()),
            CoordSpec::Expr("1e40%".into()),
        ] {
            let v = resolve_coord(&spec, span);
            assert!(v.is_finite(), "resolve_coord({spec:?}, {span}) = {v}");
        }
    }
    // Non-finite specs resolve to the neutral origin, not an arbitrary huge value.
    assert_eq!(resolve_coord(&CoordSpec::Px(f32::NAN), 1920.0), 0.0);
    assert_eq!(resolve_coord(&CoordSpec::Px(f32::INFINITY), 1920.0), 0.0);
    assert_eq!(resolve_coord(&CoordSpec::Expr("NaN%".into()), 1920.0), 0.0);
    assert_eq!(resolve_coord(&CoordSpec::Expr("inf".into()), 1920.0), 0.0);
}

// ---------------------------------------------------------------------------
// select_monitor / is_target_monitor_connected
// ---------------------------------------------------------------------------

#[test]
fn select_monitor_is_total_on_every_non_empty_list() {
    let ms = monitors();
    let targets = [
        MonitorTarget::Index(0),
        MonitorTarget::Index(1),
        MonitorTarget::Index(2),
        MonitorTarget::Index(usize::MAX),
        MonitorTarget::Name(r"\\.\DISPLAY1".into()),
        MonitorTarget::Name(r"\\.\display2".into()),
        MonitorTarget::Name("missing".into()),
        MonitorTarget::Name("primary".into()),
        MonitorTarget::Name("PRIMARY".into()),
        MonitorTarget::Name("all".into()),
        MonitorTarget::Name(String::new()),
    ];
    for target in &targets {
        assert!(
            select_monitor(target, &ms).is_some(),
            "select_monitor({target:?}) on a non-empty list must return Some"
        );
    }
    // The only way to get None is an empty monitor list.
    for target in &targets {
        assert!(select_monitor(target, &[]).is_none());
    }
}

#[test]
fn select_monitor_prefers_exact_match_then_primary() {
    let ms = monitors();
    assert_eq!(
        select_monitor(&MonitorTarget::Index(1), &ms).unwrap().id,
        r"\\.\DISPLAY2"
    );
    // Name matching is case-insensitive on both id and name.
    assert_eq!(
        select_monitor(&MonitorTarget::Name(r"\\.\display2".into()), &ms)
            .unwrap()
            .id,
        r"\\.\DISPLAY2"
    );
    // Unknown name and out-of-range index fall back to the primary monitor.
    assert_eq!(
        select_monitor(&MonitorTarget::Name("nope".into()), &ms)
            .unwrap()
            .id,
        r"\\.\DISPLAY2"
    );
    assert_eq!(
        select_monitor(&MonitorTarget::Index(99), &ms).unwrap().id,
        r"\\.\DISPLAY2"
    );
    // With no primary, the first monitor is the fallback.
    let no_primary = vec![monitor(0, "A", false, rect(0, 0, 800, 600))];
    assert_eq!(
        select_monitor(&MonitorTarget::Name("nope".into()), &no_primary)
            .unwrap()
            .id,
        "A"
    );
}

#[test]
fn connected_matches_exact_membership_and_never_falls_back() {
    let ms = monitors();
    assert!(is_target_monitor_connected(
        &MonitorTarget::Name(r"\\.\display2".into()),
        &ms
    ));
    // Exact match only: an absent monitor is disconnected even though
    // select_monitor would fall back to the primary.
    assert!(!is_target_monitor_connected(
        &MonitorTarget::Name("missing".into()),
        &ms
    ));
    assert!(!is_target_monitor_connected(
        &MonitorTarget::Name("missing".into()),
        &[]
    ));
    assert!(is_target_monitor_connected(&MonitorTarget::Index(0), &ms));
    assert!(is_target_monitor_connected(&MonitorTarget::Index(1), &ms));
    assert!(!is_target_monitor_connected(
        &MonitorTarget::Index(2),
        &ms
    ));
    assert!(!is_target_monitor_connected(&MonitorTarget::Index(0), &[]));
    // "primary"/"all" mean "the surviving display", so any non-empty list is live.
    assert!(is_target_monitor_connected(
        &MonitorTarget::Name("primary".into()),
        &ms
    ));
    assert!(is_target_monitor_connected(
        &MonitorTarget::Name("ALL".into()),
        &ms
    ));
    assert!(!is_target_monitor_connected(
        &MonitorTarget::Name("primary".into()),
        &[]
    ));
}

// ---------------------------------------------------------------------------
// resolve_widget_rect
// ---------------------------------------------------------------------------

#[test]
fn resolve_widget_rect_always_has_positive_dimensions() {
    let ms = monitors();
    for anchor in ALL_ANCHORS {
        for (w, h) in [(0, 0), (-10, -10), (-1, 500), (1, 1), (360, 176), (i32::MIN, i32::MIN), (i32::MAX, i32::MAX)] {
            let cfg = WindowConfig {
                width: w as f32,
                height: h as f32,
                anchor,
                ..Default::default()
            };
            let r = resolve_widget_rect(&cfg, w, h, &ms);
            assert!(r.width >= 1, "width {w} gave {}", r.width);
            assert!(r.height >= 1, "height {h} gave {}", r.height);
            assert_eq!(r.width, w.max(1));
            assert_eq!(r.height, h.max(1));
        }
    }
    // Even with no connected monitors the fallback must stay positive.
    let r = resolve_widget_rect(&WindowConfig::default(), 0, i32::MIN, &[]);
    assert!(r.width >= 1 && r.height >= 1);
}

#[test]
fn resolve_widget_rect_anchors_inside_work_area() {
    let ms = monitors();
    // Monitors are selected by name; DISPLAY2 has work area (1920, 0, 1280, 1024).
    for anchor in ALL_ANCHORS {
        let cfg = WindowConfig {
            monitor: MonitorTarget::Name(r"\\.\DISPLAY2".into()),
            anchor,
            keep_on_screen: true,
            ..Default::default()
        };
        let r = resolve_widget_rect(&cfg, 100, 50, &ms);
        assert_eq!(r.width, 100);
        assert_eq!(r.height, 50);
        // keep_on_screen must keep the whole rect inside the 1280x1024 work area.
        assert!(r.x >= 1920, "x={} escaped work area", r.x);
        assert!(r.y >= 0, "y={} escaped work area", r.y);
        assert!(r.x + r.width <= 1920 + 1280, "rect escaped right edge");
        assert!(r.y + r.height <= 1024, "rect escaped bottom edge");
    }
}

// ---------------------------------------------------------------------------
// clamp_to_rect
// ---------------------------------------------------------------------------

#[test]
fn clamp_to_rect_is_idempotent_and_preserves_dimensions() {
    let bounds = rect(-100, -50, 800, 600);
    let inputs = [
        rect(-1000, -1000, 800, 600),
        rect(0, 0, 100, 100),
        rect(5000, 5000, 100, 100),
        rect(-100, -50, 800, 600),
        rect(700, 550, 800, 600), // oversized in both axes
        rect(0, 0, 0, 0),
        rect(0, 0, -10, -10),
    ];
    for r in inputs {
        let once = clamp_to_rect(r.clone(), &bounds);
        let twice = clamp_to_rect(once.clone(), &bounds);
        assert_eq!(once, twice, "clamp is not idempotent for {r:?}");
        assert_eq!(once.width, r.width);
        assert_eq!(once.height, r.height);
    }
}

#[test]
fn clamp_to_rect_contains_when_it_fits() {
    let bounds = rect(-100, -50, 800, 600);
    let small = rect(9999, -9999, 300, 200);
    let c = clamp_to_rect(small, &bounds);
    assert!(c.x >= bounds.x && c.y >= bounds.y);
    assert!(c.x + c.width <= bounds.x + bounds.width);
    assert!(c.y + c.height <= bounds.y + bounds.height);
}

#[test]
fn clamp_to_rect_oversized_pins_to_bounds_origin() {
    let bounds = rect(10, 20, 100, 80);
    for r in [
        rect(-5000, -5000, 101, 81),
        rect(5000, 5000, 1000, 1000),
        rect(10, 20, i32::MAX, i32::MAX),
    ] {
        let c = clamp_to_rect(r.clone(), &bounds);
        assert_eq!(c.x, bounds.x);
        assert_eq!(c.y, bounds.y);
        assert_eq!(c.width, r.width);
        assert_eq!(c.height, r.height);
    }
}

#[test]
fn clamp_to_rect_survives_i32_extreme_bounds_and_rects() {
    let bounds_cases = [
        rect(i32::MIN, i32::MIN, i32::MAX, i32::MAX),
        rect(i32::MAX - 10, i32::MAX - 10, 10, 10),
        rect(0, 0, i32::MAX, i32::MAX),
        rect(i32::MIN, i32::MIN, 0, 0),
        rect(0, 0, -1, -1),
    ];
    let rect_cases = [
        rect(i32::MIN, i32::MIN, i32::MAX, i32::MAX),
        rect(i32::MAX, i32::MAX, 1, 1),
        rect(0, 0, i32::MIN, i32::MIN),
        rect(i32::MIN, i32::MAX, i32::MAX, 1),
        rect(0, 0, -1, -1),
    ];
    for b in bounds_cases {
        for r in rect_cases.clone() {
            let c = clamp_to_rect(r.clone(), &b);
            assert_eq!(c.width, r.width);
            assert_eq!(c.height, r.height);
            // Idempotence must hold even when the arithmetic saturates.
            assert_eq!(clamp_to_rect(c.clone(), &b), c, "non-idempotent at extremes");
            // When the rect fits, it must be contained.
            if r.width <= b.width && r.height <= b.height && r.width >= 0 && r.height >= 0 {
                assert!(c.x >= b.x);
                assert!(c.y >= b.y);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// snap_rect_to_edges
// ---------------------------------------------------------------------------

#[test]
fn snap_rect_to_edges_invariants() {
    let work = rect(0, 0, 1920, 1040);
    let siblings = [rect(400, 100, 200, 150), rect(1000, 600, 300, 200)];
    let threshold = 12;
    let inputs = [
        rect(7, 7, 100, 100),
        rect(607, 106, 180, 120),
        rect(1919, 1039, 100, 100),
        rect(-50, -50, 100, 100),
        rect(5000, 5000, 10, 10),
        rect(0, 0, 0, 0),
    ];
    for r in inputs {
        let s = snap_rect_to_edges(r.clone(), &work, &siblings, threshold);
        // Dimensions are invariant.
        assert_eq!(s.width, r.width);
        assert_eq!(s.height, r.height);
        // Displacement is bounded by the (non-negative) threshold.
        assert!(
            (s.x - r.x).abs() <= threshold,
            "x moved {} > {threshold}",
            s.x - r.x
        );
        assert!(
            (s.y - r.y).abs() <= threshold,
            "y moved {} > {threshold}",
            s.y - r.y
        );
        // Snapping is idempotent once the rect is on a candidate edge.
        assert_eq!(
            snap_rect_to_edges(s.clone(), &work, &siblings, threshold),
            s,
            "snap is not idempotent for {r:?}"
        );
    }
}

#[test]
fn snap_rect_to_edges_never_moves_for_negative_threshold() {
    let work = rect(0, 0, 1920, 1040);
    let siblings = [rect(400, 100, 200, 150)];
    for threshold in [-1, -12, i32::MIN] {
        for r in [rect(0, 0, 100, 100), rect(607, 106, 180, 120)] {
            assert_eq!(
                snap_rect_to_edges(r.clone(), &work, &siblings, threshold),
                r,
                "negative threshold {threshold} moved {r:?}"
            );
        }
    }
}

#[test]
fn snap_rect_to_edges_snaps_to_matching_edges() {
    let work = rect(0, 0, 1920, 1040);
    let sibling = rect(400, 100, 200, 150);
    let r = rect(607, 106, 180, 120);
    let s = snap_rect_to_edges(r, &work, &[sibling], 12);
    assert_eq!(s.x, 600); // sibling right edge 400+200
    assert_eq!(s.y, 100); // sibling top edge
}

#[test]
fn snap_rect_to_edges_survives_i32_extreme_inputs() {
    let extremes = [
        rect(i32::MIN, i32::MIN, i32::MAX, i32::MAX),
        rect(i32::MAX - 10, i32::MAX - 10, 10, 10),
        rect(0, 0, i32::MAX, i32::MAX),
        rect(i32::MIN, i32::MIN, i32::MIN, i32::MIN),
    ];
    let works = [
        rect(i32::MIN, i32::MIN, i32::MAX, i32::MAX),
        rect(i32::MAX - 100, i32::MAX - 100, 100, 100),
        rect(i32::MIN, 0, 0, i32::MAX),
    ];
    for work in works {
        for r in extremes.clone() {
            let s = snap_rect_to_edges(r.clone(), &work, &extremes, i32::MAX);
            assert_eq!(s.width, r.width);
            assert_eq!(s.height, r.height);
        }
    }
}

// ---------------------------------------------------------------------------
// parse_hotkey_chord
// ---------------------------------------------------------------------------

mod hotkey {
    use lightitup_win::parse_hotkey_chord;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN,
    };

    #[test]
    fn modifier_order_is_commutative_and_duplicates_are_idempotent() {
        let a = parse_hotkey_chord("Alt+Ctrl+K").unwrap();
        let b = parse_hotkey_chord("Ctrl+Alt+k").unwrap();
        assert_eq!(a, b);
        assert_eq!(a.0.0, MOD_ALT.0 | MOD_CONTROL.0 | MOD_NOREPEAT.0);
        assert_eq!(a.1, 'K' as u32);

        let dup = parse_hotkey_chord("Ctrl+Ctrl+Shift+Shift+K").unwrap();
        let single = parse_hotkey_chord("Ctrl+Shift+K").unwrap();
        assert_eq!(dup, single);

        // Full reordering, mixed case, aliases.
        let all = parse_hotkey_chord("win+SHIFT+Control+ALT+K").unwrap();
        let reordered = parse_hotkey_chord("Alt+Ctrl+Shift+Super+k").unwrap();
        assert_eq!(all, reordered);
        assert_eq!(
            all.0.0,
            MOD_WIN.0 | MOD_SHIFT.0 | MOD_CONTROL.0 | MOD_ALT.0 | MOD_NOREPEAT.0
        );
    }

    #[test]
    fn mode_norepeat_is_always_set() {
        for chord in [
            "K",
            "Ctrl+K",
            "Alt+Shift+F5",
            "Ctrl+Space",
            "Ctrl+Tab",
            "Ctrl+Enter",
            "Ctrl+Esc",
        ] {
            let (mods, _) = parse_hotkey_chord(chord).unwrap();
            assert_ne!(
                mods.0 & MOD_NOREPEAT.0,
                0,
                "MOD_NOREPEAT missing from {chord}"
            );
        }
    }

    #[test]
    fn exactly_one_non_modifier_key_is_required() {
        // Zero keys.
        for chord in ["", "Ctrl", "Ctrl+Alt", "Alt+Shift+Win"] {
            assert!(
                parse_hotkey_chord(chord).is_err(),
                "{chord} has no key token"
            );
        }
        // Two or more keys, including a duplicated key.
        for chord in ["Ctrl+K+L", "A+B", "Ctrl+K+K", "K+Ctrl+L", "F1+F2"] {
            assert!(
                parse_hotkey_chord(chord).is_err(),
                "{chord} has multiple key tokens"
            );
        }
        // Exactly one key, modifier before or after it, is accepted.
        for chord in ["K", "Ctrl+K", "K+Ctrl", "Ctrl+Shift+f5", "Ctrl+Space"] {
            assert!(
                parse_hotkey_chord(chord).is_ok(),
                "{chord} should parse"
            );
        }
    }

    #[test]
    fn key_forms_and_rejected_keys() {
        let (_, vk) = parse_hotkey_chord("Ctrl+f5").unwrap();
        assert_eq!(vk, 0x74);
        let (_, vk) = parse_hotkey_chord("Ctrl+F12").unwrap();
        assert_eq!(vk, 0x7B);
        // Out of the supported F1..F12 range.
        for chord in ["Ctrl+F0", "Ctrl+F13", "Ctrl+F99"] {
            assert!(parse_hotkey_chord(chord).is_err());
        }
        // Named keys are case-insensitive.
        for (chord, expected) in [
            ("Ctrl+Space", 0x20u32),
            ("Ctrl+TAB", 0x09),
            ("Ctrl+Return", 0x0D),
            ("Ctrl+ESCAPE", 0x1B),
        ] {
            assert_eq!(parse_hotkey_chord(chord).unwrap().1, expected);
        }
        // Digits map to their ASCII virtual-key codes.
        assert_eq!(parse_hotkey_chord("Ctrl+7").unwrap().1, '7' as u32);
        // Unknown multi-character keys and unsupported punctuation are rejected.
        for chord in ["Ctrl+UnknownKey", "Ctrl+-", "Ctrl+F1x"] {
            assert!(parse_hotkey_chord(chord).is_err());
        }
    }
}
