//! Conformance tests for the color/gradient/shadow parsers and the StyleProps
//! merge monoid, mirroring the Bend laws in `specs/color_style`.

use lightitup_protocol::{ScalarOrPx, StyleProps, WidgetNode};
use lightitup_render::{
    merge_styles, parse_box_shadow, parse_class_list, parse_color, parse_paint, resolve_node_style,
    PaintFill, Rgba,
};

fn px(v: f32) -> Option<ScalarOrPx> {
    Some(ScalarOrPx::Px(v))
}

fn approx(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-5
}

// --- hex shorthand / case-insensitivity ---------------------------------

#[test]
fn hex_shorthand_equals_expanded_and_is_case_insensitive() {
    assert_eq!(parse_color("#fff"), parse_color("#FFFFFF"));
    assert_eq!(parse_color("#FfF"), parse_color("#ffffff"));
    assert_eq!(parse_color("#fa08"), parse_color("#FFAA0088"));
    assert_eq!(parse_color("#fa08"), parse_color("#ffaa0088"));
    assert_eq!(parse_color("#123456"), parse_color("#123456"));
    assert!(parse_color("#ggg").is_none());
    assert!(parse_color("#12345").is_none());
    assert!(parse_color("#").is_none());
    // Non-ASCII bytes and non-hex signs must not panic or slip through.
    assert!(parse_color("#a\u{1F600}b").is_none());
    assert!(parse_color("#+1+2+3").is_none());
}

// --- rgb == rgba(_, _, _, 1.0) ------------------------------------------

#[test]
fn rgb_equals_opaque_rgba() {
    assert_eq!(parse_color("rgb(10, 20, 30)"), parse_color("rgba(10, 20, 30, 1.0)"));
    assert_eq!(parse_color("RGB(10,20,30)"), parse_color("rgba(10,20,30,1)"));
    assert_eq!(parse_color("rgb(100%, 0%, 50%)"), parse_color("rgba(255, 0, 127.5, 1.0)"));
}

// --- non-finite (NaN/Inf) color components are rejected ------------------

#[test]
fn color_rejects_nan_and_inf() {
    for s in [
        "rgb(nan, 0, 0)",
        "rgb(0, inf, 0)",
        "rgb(0, 0, -inf)",
        "rgba(0, 0, 0, nan)",
        "rgba(0, 0, 0, inf)",
        "rgba(NaN, 0, 0, 1)",
        "rgb(nan%, 0%, 0%)",
        "rgb(0%, inf%, 0%)",
    ] {
        assert!(parse_color(s).is_none(), "expected rejection for {s:?}");
    }
}

// --- with_alpha is always finite and clamped ----------------------------

#[test]
fn with_alpha_clamps_and_stays_finite() {
    let c = Rgba { r: 1.0, g: 0.5, b: 0.25, a: 0.5 };
    assert!(approx(c.with_alpha(0.5).a, 0.25));
    assert!(approx(c.with_alpha(2.0).a, 1.0));
    assert!(approx(c.with_alpha(-1.0).a, 0.0));
    let nan = c.with_alpha(f32::NAN);
    assert!(nan.a.is_finite() && (0.0..=1.0).contains(&nan.a));
    let inf = c.with_alpha(f32::INFINITY);
    assert!(inf.a.is_finite() && (0.0..=1.0).contains(&inf.a));

    // 0.0 * inf is NaN; the product check must still yield a finite alpha.
    for alpha in [f32::INFINITY, f32::NEG_INFINITY, f32::NAN] {
        let a = Rgba::TRANSPARENT.with_alpha(alpha);
        assert!(a.a.is_finite(), "alpha {:?} produced {}", alpha, a.a);
        assert!((0.0..=1.0).contains(&a.a));
    }
}

// --- gradients ----------------------------------------------------------

#[test]
fn gradient_defaults_and_stop_normalization() {
    match parse_paint("linear-gradient(red, blue)").expect("two-stop gradient") {
        PaintFill::LinearGradient { angle_deg, stops } => {
            assert!(approx(angle_deg, 180.0));
            assert_eq!(stops.len(), 2);
            assert!(approx(stops[0].offset, 0.0));
            assert!(approx(stops[1].offset, 1.0));
        }
        _ => panic!("expected linear gradient"),
    }

    match parse_paint("linear-gradient(90deg, red 20%, blue 80%)").expect("explicit stops") {
        PaintFill::LinearGradient { angle_deg, stops } => {
            assert!(approx(angle_deg, 90.0));
            assert!(approx(stops[0].offset, 0.2));
            assert!(approx(stops[1].offset, 0.8));
        }
        _ => panic!("expected linear gradient"),
    }

    match parse_paint("linear-gradient(rgba(255,0,0,0.5), #0000ff)").expect("rgba stop") {
        PaintFill::LinearGradient { stops, .. } => {
            assert!(approx(stops[0].color.a, 0.5));
        }
        _ => panic!("expected linear gradient"),
    }
}

#[test]
fn gradient_rejects_nan_and_inf() {
    for s in [
        "linear-gradient(nan deg, red, blue)",
        "linear-gradient(inf deg, red, blue)",
        "linear-gradient(90deg, red nan%, blue)",
        "linear-gradient(90deg, red inf, blue)",
        "linear-gradient(90deg, rgb(nan,0,0), blue)",
    ] {
        assert!(parse_paint(s).is_none(), "expected rejection for {s:?}");
    }
    assert!(parse_paint("linear-gradient()").is_none());
    assert!(parse_paint("linear-gradient(90deg)").is_none());
}

// --- box shadows --------------------------------------------------------

#[test]
fn box_shadow_accepts_two_token_offsets_and_optional_blur() {
    let s = parse_box_shadow("2px 4px").expect("2-token shadow");
    assert!(approx(s.offset_x, 2.0) && approx(s.offset_y, 4.0));
    assert!(approx(s.blur, 8.0));

    let s = parse_box_shadow("2px 4px 6px rgba(0,0,0,0.3)").expect("3-token shadow");
    assert!(approx(s.blur, 6.0));
    assert!(approx(s.color.a, 0.3));

    let s = parse_box_shadow("#000 2px 4px").expect("color-first shadow");
    assert!(approx(s.offset_x, 2.0) && approx(s.offset_y, 4.0));

    // 4-length shadows (offset-x, offset-y, blur, spread) are valid CSS.
    let s = parse_box_shadow("0 0 9px 3px rgba(255,150,50,0.55)").expect("4-length shadow");
    assert!(approx(s.blur, 9.0));
    assert!(approx(s.color.a, 0.55));
}

#[test]
fn box_shadow_rejects_garbage_and_non_finite_offsets() {
    for s in [
        "0px 2px garbage",
        "0px 2px 4px garbage",
        "nan 2px",
        "0px inf",
        "1px",
        "0px 2px 4px 6px 8px",
    ] {
        assert!(parse_box_shadow(s).is_none(), "expected rejection for {s:?}");
    }
}

// --- merge_styles monoid ------------------------------------------------

#[test]
fn merge_styles_is_a_monoid() {
    let empty = StyleProps::default();
    let a = parse_class_list("p-2 bg-red hover:p-1");
    let b = parse_class_list("p-4 flex hover:bg-blue");
    let c = parse_class_list("p-6 active:p-3");

    assert_eq!(merge_styles(&empty, &a), a, "left identity");
    assert_eq!(merge_styles(&a, &empty), a, "right identity");
    assert_eq!(
        merge_styles(&merge_styles(&a, &b), &c),
        merge_styles(&a, &merge_styles(&b, &c)),
        "associativity"
    );
    assert_eq!(merge_styles(&a, &a), a, "idempotence");
}

#[test]
fn merge_styles_is_right_biased() {
    let base = parse_class_list("p-2 bg-red flex");
    let overlay = parse_class_list("p-4 bg-blue");

    let merged = merge_styles(&base, &overlay);
    assert_eq!(merged.padding_top, px(16.0));
    assert_eq!(merged.padding_bottom, px(16.0));
    assert_eq!(merged.background, overlay.background);
    // Untouched fields survive from the base.
    assert_eq!(merged.display.as_deref(), Some("flex"));
}

// --- spacing scale ------------------------------------------------------

#[test]
fn spacing_scale_sets_expected_sides() {
    let s = parse_class_list("p-4");
    assert_eq!(s.padding_top, px(16.0));
    assert_eq!(s.padding_right, px(16.0));
    assert_eq!(s.padding_bottom, px(16.0));
    assert_eq!(s.padding_left, px(16.0));

    let s = parse_class_list("px-2");
    assert_eq!(s.padding_left, px(8.0));
    assert_eq!(s.padding_right, px(8.0));
    assert_eq!(s.padding_top, None);
    assert_eq!(s.padding_bottom, None);

    let s = parse_class_list("py-3");
    assert_eq!(s.padding_top, px(12.0));
    assert_eq!(s.padding_bottom, px(12.0));
    assert_eq!(s.padding_left, None);
    assert_eq!(s.padding_right, None);
}

#[test]
fn spacing_later_tokens_override_earlier_ones() {
    let s = parse_class_list("p-2 p-6");
    assert_eq!(s.padding_top, px(24.0));
    assert_eq!(s.padding_left, px(24.0));

    let s = parse_class_list("p-4 px-1 py-2");
    assert_eq!(s.padding_top, px(8.0));
    assert_eq!(s.padding_bottom, px(8.0));
    assert_eq!(s.padding_left, px(4.0));
    assert_eq!(s.padding_right, px(4.0));

    let s = parse_class_list("m-2 mx-1");
    assert_eq!(s.margin_top, px(8.0));
    assert_eq!(s.margin_bottom, px(8.0));
    assert_eq!(s.margin_left, px(4.0));
    assert_eq!(s.margin_right, px(4.0));
}

// --- utility parsing / non-finite rejection -----------------------------

#[test]
fn utility_values_reject_nan_and_inf() {
    let s = parse_class_list(
        "opacity-nan opacity-inf p-nan gap-inf w-nan border-nan bg-red/nan bg-red/inf",
    );
    assert_eq!(s.opacity, None);
    assert_eq!(s.padding_top, None);
    assert_eq!(s.gap, None);
    assert_eq!(s.width, None);
    assert_eq!(s.border_width, None);
    assert_eq!(s.background, None);

    // Multiplication by the 4px scale must not overflow into Infinity.
    let s = parse_class_list("p-1e38 w-1e38 h-1e38 m-1e38");
    assert_eq!(s.padding_top, None);
    assert_eq!(s.width, None);
    assert_eq!(s.height, None);
    assert_eq!(s.margin_top, None);
}

#[test]
fn parse_class_list_nests_hover_and_active() {
    let s = parse_class_list("p-2 hover:p-4 active:p-6 hover:bg-red");
    assert_eq!(s.padding_top, px(8.0));
    let hover = s.hover.as_deref().expect("hover state");
    assert_eq!(hover.padding_top, px(16.0));
    assert!(hover.background.is_some());
    let active = s.active.as_deref().expect("active state");
    assert_eq!(active.padding_top, px(24.0));
}

// --- resolve_node_style precedence lattice -------------------------------

#[test]
fn resolve_node_style_precedence_class_inline_hover_active() {
    let mut node = WidgetNode {
        class_name: Some("p-2 bg-red".into()),
        ..Default::default()
    };
    node.style = parse_class_list("p-3 hover:p-5 active:p-7 bg-blue");
    node.style.hover = Some(Box::new(parse_class_list("p-5")));
    node.style.active = Some(Box::new(parse_class_list("p-7")));

    // class < inline
    let base = resolve_node_style(&node, false, false);
    assert_eq!(base.padding_top, px(12.0)); // inline p-3
    assert_eq!(base.background, node.style.background); // inline bg-blue

    // inline < hover
    let hovered = resolve_node_style(&node, true, false);
    assert_eq!(hovered.padding_top, px(20.0)); // hover p-5

    // hover < active
    let active = resolve_node_style(&node, false, true);
    assert_eq!(active.padding_top, px(28.0)); // active p-7
}

#[test]
fn resolve_node_style_active_beats_hover() {
    let mut node = WidgetNode {
        class_name: Some("text-red".into()),
        ..Default::default()
    };
    node.style.hover = Some(Box::new(parse_class_list("bg-red")));
    node.style.active = Some(Box::new(parse_class_list("bg-green")));

    let active = resolve_node_style(&node, true, true);
    assert_eq!(active.background, parse_class_list("bg-green").background);
}
