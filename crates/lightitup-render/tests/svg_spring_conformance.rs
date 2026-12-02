//! Native conformance tests for the SVG `d` parser and the discrete spring
//! animator, mirroring the Bend laws in `specs/svg_spring`.

use lightitup_protocol::{MotionSpec, NodeKind, ScalarOrPx, StyleProps, TransformSpec, WidgetNode};
use lightitup_render::svg_path::{PathSegment, parse_svg_path_data};
use lightitup_render::{
    DWriteTextMeasurer, SpringSpec, SpringState, WidgetSpringAnimator, compute_layout,
};

fn approx(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

// --- tokenization ---------------------------------------------------------

#[test]
fn adjacent_decimals_split_into_two_numbers() {
    let p = parse_svg_path_data("M1.5.5L3.5.5");
    assert_eq!(
        p.segments,
        vec![
            PathSegment::MoveTo(1.5, 0.5),
            PathSegment::LineTo(3.5, 0.5),
        ]
    );
    assert!(approx(p.min_x, 1.5) && approx(p.max_x, 3.5));
    assert!(approx(p.min_y, 0.5) && approx(p.max_y, 0.5));
}

#[test]
fn sign_separated_numbers_split() {
    let p = parse_svg_path_data("M1+2L3+4");
    assert_eq!(
        p.segments,
        vec![
            PathSegment::MoveTo(1.0, 2.0),
            PathSegment::LineTo(3.0, 4.0),
        ]
    );

    let p = parse_svg_path_data("M1-2L3-4");
    assert_eq!(
        p.segments,
        vec![
            PathSegment::MoveTo(1.0, -2.0),
            PathSegment::LineTo(3.0, -4.0),
        ]
    );
}

// --- relative / absolute equivalence -------------------------------------

#[test]
fn relative_and_absolute_lines_are_equivalent() {
    let rel = parse_svg_path_data("M 5 5 l 10 20");
    let abs = parse_svg_path_data("M 5 5 L 15 25");
    assert_eq!(rel.segments, abs.segments);
    assert_eq!(
        rel.segments,
        vec![
            PathSegment::MoveTo(5.0, 5.0),
            PathSegment::LineTo(15.0, 25.0),
        ]
    );
}

// --- implicit LineTo after MoveTo ----------------------------------------

#[test]
fn coordinate_pairs_after_move_are_lines() {
    let p = parse_svg_path_data("M 0 0 10 0 10 10");
    assert_eq!(
        p.segments,
        vec![
            PathSegment::MoveTo(0.0, 0.0),
            PathSegment::LineTo(10.0, 0.0),
            PathSegment::LineTo(10.0, 10.0),
        ]
    );
}

// --- close resets the current point --------------------------------------

#[test]
fn close_resets_current_point_to_subpath_start() {
    let p = parse_svg_path_data("M 10 10 L 20 20 Z l 5 5");
    assert_eq!(
        p.segments,
        vec![
            PathSegment::MoveTo(10.0, 10.0),
            PathSegment::LineTo(20.0, 20.0),
            PathSegment::Close,
            PathSegment::LineTo(15.0, 15.0),
        ]
    );
}

// --- smooth cubic / quadratic commands -----------------------------------

#[test]
fn smooth_cubic_reflects_previous_control_point_and_emits() {
    let p = parse_svg_path_data("M 0 0 C 10 0 20 10 30 10 S 50 20 60 20");
    assert_eq!(
        p.segments,
        vec![
            PathSegment::MoveTo(0.0, 0.0),
            PathSegment::CubicTo(10.0, 0.0, 20.0, 10.0, 30.0, 10.0),
            PathSegment::CubicTo(40.0, 10.0, 50.0, 20.0, 60.0, 20.0),
        ]
    );
}

#[test]
fn smooth_relative_cubic_reflects_and_emits() {
    let p = parse_svg_path_data("M 10 10 C 20 10 30 20 40 20 s 20 10 30 10");
    assert_eq!(
        p.segments.last(),
        Some(&PathSegment::CubicTo(50.0, 20.0, 60.0, 30.0, 70.0, 30.0))
    );
}

#[test]
fn smooth_quadratic_reflects_previous_control_point_and_emits() {
    let p = parse_svg_path_data("M 0 0 Q 10 0 20 0 T 40 0");
    assert_eq!(
        p.segments,
        vec![
            PathSegment::MoveTo(0.0, 0.0),
            PathSegment::QuadTo(10.0, 0.0, 20.0, 0.0),
            PathSegment::QuadTo(30.0, 0.0, 40.0, 0.0),
        ]
    );
}

#[test]
fn smooth_relative_quadratic_reflects_and_emits() {
    let p = parse_svg_path_data("M 10 10 Q 20 10 30 10 t 20 0");
    assert_eq!(
        p.segments.last(),
        Some(&PathSegment::QuadTo(40.0, 10.0, 50.0, 10.0))
    );
}

#[test]
fn smooth_after_close_uses_current_point_not_pre_close_control() {
    // C builds a control point, then Z resets to the subpath start. The
    // following S must reflect the current point (0,0), not C's control.
    let p = parse_svg_path_data("M 0 0 C 10 0 20 10 30 10 Z S 40 20 50 20");
    assert_eq!(
        p.segments.last(),
        Some(&PathSegment::CubicTo(0.0, 0.0, 40.0, 20.0, 50.0, 20.0))
    );

    // Same for Q then Z then T.
    let p = parse_svg_path_data("M 0 0 Q 10 0 20 0 Z T 30 0");
    assert_eq!(
        p.segments.last(),
        Some(&PathSegment::QuadTo(0.0, 0.0, 30.0, 0.0))
    );
}

// --- bounding box + empty fallback ---------------------------------------

#[test]
fn bounding_box_is_sound_and_contains_endpoints() {
    let p = parse_svg_path_data("M 1 2 L -3 8 Q 0 20 5 6 C 7 7 9 9 11 3 Z");
    assert!(p.min_x <= p.max_x);
    assert!(p.min_y <= p.max_y);
    for seg in &p.segments {
        let pt = match *seg {
            PathSegment::MoveTo(x, y)
            | PathSegment::LineTo(x, y)
            | PathSegment::QuadTo(_, _, x, y) => Some((x, y)),
            PathSegment::CubicTo(_, _, _, _, x, y) => Some((x, y)),
            PathSegment::Close => None,
        };
        if let Some((x, y)) = pt {
            assert!(x >= p.min_x && x <= p.max_x, "x {x} outside box");
            assert!(y >= p.min_y && y <= p.max_y, "y {y} outside box");
        }
    }
}

#[test]
fn empty_or_numberless_paths_fall_back_to_unit_square() {
    for d in ["", "   ", "M", "Z"] {
        let p = parse_svg_path_data(d);
        assert_eq!((p.min_x, p.min_y, p.max_x, p.max_y), (0.0, 0.0, 1.0, 1.0));
    }
}

// --- spring: fixed point --------------------------------------------------

#[test]
fn settled_spring_is_a_fixed_point() {
    let mut s = SpringState::new(5.0, SpringSpec::snappy());
    s.set_target(5.0);
    let before = s;
    assert!(!s.step(1.0 / 60.0));
    assert_eq!(s, before);
    assert_eq!(s.velocity, 0.0);
}

// --- spring: translation equivariance ------------------------------------

#[test]
fn spring_step_is_translation_equivariant() {
    let dt = 1.0 / 60.0;
    let c = 37.5;
    let mut a = SpringState::new(10.0, SpringSpec::default_motion());
    a.set_target(90.0);
    let mut b = SpringState::new(10.0 + c, SpringSpec::default_motion());
    b.set_target(90.0 + c);

    assert_eq!(a.step(dt), b.step(dt));
    assert!(
        approx(b.value - a.value, c),
        "values {} vs {} differ by {}",
        a.value,
        b.value,
        b.value - a.value
    );
    assert!(
        approx(a.velocity, b.velocity),
        "velocities {} vs {}",
        a.velocity,
        b.velocity
    );
}

// --- spring: non-finite recovery ----------------------------------------

#[test]
fn non_finite_state_recovers_to_finite_target_or_zero() {
    let dt = 1.0 / 60.0;

    // NaN value, finite target -> snap to target.
    let mut s = SpringState::new(f32::NAN, SpringSpec::snappy());
    s.set_target(12.0);
    assert!(!s.step(dt));
    assert_eq!(s.value, 12.0);
    assert_eq!(s.target, 12.0);
    assert_eq!(s.velocity, 0.0);

    // Non-finite target -> snap to 0 and make everything finite.
    let mut s = SpringState::new(3.0, SpringSpec::snappy());
    s.set_target(f32::INFINITY);
    assert!(!s.step(dt));
    assert_eq!(s.value, 0.0);
    assert_eq!(s.target, 0.0);
    assert_eq!(s.velocity, 0.0);

    // Non-finite velocity / dt also recover.
    let mut s = SpringState::new(1.0, SpringSpec::snappy());
    s.velocity = f32::NEG_INFINITY;
    s.set_target(1.0);
    assert!(!s.step(dt));
    assert!(s.value.is_finite() && s.velocity.is_finite() && s.target.is_finite());

    let mut s = SpringState::new(1.0, SpringSpec::snappy());
    s.set_target(2.0);
    assert!(!s.step(f32::NAN));
    assert!(s.value.is_finite() && s.velocity.is_finite() && s.target.is_finite());
}

// --- spring animator: rest/active agreement + clamping -------------------

fn animated_node(changed: bool) -> WidgetNode {
    let (opacity, scale, bg, w, h): (f32, f32, &str, f32, f32) = if changed {
        (1.0, 1.4, "#ffffff", 200.0, 120.0)
    } else {
        (0.4, 0.6, "#000000", 80.0, 40.0)
    };
    WidgetNode {
        key: Some("card".into()),
        kind: NodeKind::Box,
        style: StyleProps {
            width: Some(ScalarOrPx::Px(w)),
            height: Some(ScalarOrPx::Px(h)),
            opacity: Some(opacity),
            background: Some(bg.into()),
            transform: Some(TransformSpec {
                scale: Some(scale),
                ..Default::default()
            }),
            ..Default::default()
        },
        motion: Some(MotionSpec {
            spring: Some("snappy".into()),
            ..Default::default()
        }),
        ..Default::default()
    }
}

#[test]
fn animator_active_agrees_with_step_and_outputs_are_clamped() {
    let measurer = DWriteTextMeasurer::new().expect("dwrite");
    let base = compute_layout(&animated_node(false), 240.0, 160.0, &measurer).unwrap();
    let mut target = compute_layout(&animated_node(true), 240.0, 160.0, &measurer).unwrap();

    let mut anim = WidgetSpringAnimator::new();
    anim.sync_targets(&base);
    assert!(!anim.is_active());
    anim.sync_targets(&target);
    assert!(anim.is_active());

    let mut ticks = 0;
    loop {
        let moving = anim.step_and_apply(1.0 / 60.0, &mut target);
        assert_eq!(
            moving,
            anim.is_active(),
            "step()/is_active() disagreement at tick {ticks}"
        );
        let node = &target.nodes[0];
        let opacity = node.style.opacity.unwrap();
        assert!((0.0..=1.0).contains(&opacity), "opacity {opacity}");
        assert!(node.width >= 0.0 && node.height >= 0.0);
        if let Some(bg) = node.style.background.as_deref() {
            let c = lightitup_render::parse_color(bg).expect("animated bg stays parseable");
            for ch in [c.r, c.g, c.b, c.a] {
                assert!((0.0..=1.0).contains(&ch), "bg channel {ch} out of range");
            }
        }
        ticks += 1;
        if !moving {
            break;
        }
        assert!(ticks < 240, "spring did not settle");
    }
    assert!(!anim.is_active());
}
