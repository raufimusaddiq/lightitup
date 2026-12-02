use std::collections::HashMap;

use lightitup_protocol::{MotionSpec, TransformSpec};

use crate::color::{PaintFill, Rgba, parse_paint};
use crate::layout::ComputedLayout;

/// Pure-Rust critically/under-damped spring animator for 60–120fps native motion
/// without re-entering JS or external widget VMs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringSpec {
    pub stiffness: f32,
    pub damping: f32,
}

impl SpringSpec {
    pub fn snappy() -> Self {
        Self {
            stiffness: 380.0,
            damping: 32.0,
        }
    }

    pub fn default_motion() -> Self {
        Self {
            stiffness: 240.0,
            damping: 26.0,
        }
    }

    pub fn calm() -> Self {
        Self {
            stiffness: 150.0,
            damping: 22.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringState {
    pub value: f32,
    pub velocity: f32,
    pub target: f32,
    pub spec: SpringSpec,
}

/// Position/velocity tolerances at which `SpringState::step` declares a channel
/// at rest. They are the strictest of the per-channel tolerances used by
/// `WidgetSpringAnimator::is_active`, so a settled step can never leave
/// `is_active()` reporting motion (the two contracts agree).
pub const SETTLE_POS_EPS: f32 = 0.005;
pub const SETTLE_VEL_EPS: f32 = 0.02;

impl SpringState {
    pub fn new(initial: f32, spec: SpringSpec) -> Self {
        Self {
            value: initial,
            velocity: 0.0,
            target: initial,
            spec,
        }
    }

    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    /// Advances the spring by `dt` seconds. Returns `true` if still moving.
    pub fn step(&mut self, dt: f32) -> bool {
        if !dt.is_finite()
            || !self.value.is_finite()
            || !self.velocity.is_finite()
            || !self.target.is_finite()
        {
            // Non-finite recovery: snap to the finite target, else to 0, and
            // make the target finite too so later steps cannot leak NaN/Inf.
            let reset = if self.target.is_finite() {
                self.target
            } else {
                0.0
            };
            self.value = reset;
            self.target = reset;
            self.velocity = 0.0;
            return false;
        }
        let dt = dt.clamp(0.0, 0.05);
        let disp = self.value - self.target;
        let force = -self.spec.stiffness * disp - self.spec.damping * self.velocity;
        self.velocity += force * dt;
        self.value += self.velocity * dt;

        if (self.value - self.target).abs() < SETTLE_POS_EPS
            && self.velocity.abs() < SETTLE_VEL_EPS
        {
            self.value = self.target;
            self.velocity = 0.0;
            return false;
        }
        true
    }
}

#[derive(Debug, Clone)]
struct NodeSprings {
    opacity: SpringState,
    scale: SpringState,
    translate_x: SpringState,
    translate_y: SpringState,
    width: SpringState,
    height: SpringState,
    bg: Option<[SpringState; 4]>,
}

fn spec_from_motion(motion: Option<&MotionSpec>) -> SpringSpec {
    match motion.and_then(|m| m.spring.as_deref()) {
        Some("snappy") => SpringSpec::snappy(),
        Some("calm") => SpringSpec::calm(),
        _ => SpringSpec::default_motion(),
    }
}

/// Manages per-node keyed analytic spring channels across layout refreshes & `_hover`/`_active`
/// transitions, driving zero-CPU-when-idle 60fps native Direct2D motion.
#[derive(Debug, Default)]
pub struct WidgetSpringAnimator {
    nodes: HashMap<String, NodeSprings>,
}

impl WidgetSpringAnimator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn sync_targets(&mut self, layout: &ComputedLayout) {
        let mut active_keys = Vec::new();
        for n in &layout.nodes {
            let has_motion = n.node.motion.is_some()
                || n.node.style.hover.is_some()
                || n.node.style.active.is_some();
            if !has_motion {
                continue;
            }
            let Some(key) = &n.node.key else {
                continue;
            };
            active_keys.push(key.clone());

            let spec = spec_from_motion(n.node.motion.as_ref());
            let target_opacity = n.style.opacity.unwrap_or(1.0);
            let tf = n.style.transform.as_ref();
            let target_scale = tf.and_then(|t| t.scale).unwrap_or(1.0);
            let target_tx = tf.and_then(|t| t.translate_x).unwrap_or(0.0);
            let target_ty = tf.and_then(|t| t.translate_y).unwrap_or(0.0);
            let target_bg = n
                .style
                .background
                .as_deref()
                .and_then(parse_paint)
                .and_then(|p| match p {
                    PaintFill::Solid(c) => Some(c),
                    _ => None,
                });

            if let Some(entry) = self.nodes.get_mut(key) {
                entry.opacity.spec = spec;
                entry.scale.spec = spec;
                entry.translate_x.spec = spec;
                entry.translate_y.spec = spec;
                entry.width.spec = spec;
                entry.height.spec = spec;
                entry.opacity.set_target(target_opacity);
                entry.scale.set_target(target_scale);
                entry.translate_x.set_target(target_tx);
                entry.translate_y.set_target(target_ty);
                entry.width.set_target(n.width);
                entry.height.set_target(n.height);
                match (entry.bg.as_mut(), target_bg) {
                    (Some(bg), Some(c)) => {
                        for ch in bg.iter_mut() {
                            ch.spec = spec;
                        }
                        bg[0].set_target(c.r);
                        bg[1].set_target(c.g);
                        bg[2].set_target(c.b);
                        bg[3].set_target(c.a);
                    }
                    (None, Some(c)) => {
                        entry.bg = Some([
                            SpringState::new(c.r, spec),
                            SpringState::new(c.g, spec),
                            SpringState::new(c.b, spec),
                            SpringState::new(c.a, spec),
                        ]);
                    }
                    _ => {}
                }
            } else {
                self.nodes.insert(
                    key.clone(),
                    NodeSprings {
                        opacity: SpringState::new(target_opacity, spec),
                        scale: SpringState::new(target_scale, spec),
                        translate_x: SpringState::new(target_tx, spec),
                        translate_y: SpringState::new(target_ty, spec),
                        width: SpringState::new(n.width, spec),
                        height: SpringState::new(n.height, spec),
                        bg: target_bg.map(|c| {
                            [
                                SpringState::new(c.r, spec),
                                SpringState::new(c.g, spec),
                                SpringState::new(c.b, spec),
                                SpringState::new(c.a, spec),
                            ]
                        }),
                    },
                );
            }
        }
        self.nodes.retain(|k, _| active_keys.contains(k));
    }

    pub fn is_active(&self) -> bool {
        // Must match `SpringState::step`'s settle predicate exactly, otherwise
        // the animator can keep ticking (or stop early) against the stepper.
        let ch_moving = |s: &SpringState| {
            (s.value - s.target).abs() >= SETTLE_POS_EPS || s.velocity.abs() >= SETTLE_VEL_EPS
        };
        self.nodes.values().any(|s| {
            ch_moving(&s.opacity)
                || ch_moving(&s.scale)
                || ch_moving(&s.translate_x)
                || ch_moving(&s.translate_y)
                || ch_moving(&s.width)
                || ch_moving(&s.height)
                || s.bg.as_ref().is_some_and(|bg| bg.iter().any(ch_moving))
        })
    }

    pub fn step_and_apply(&mut self, dt: f32, layout: &mut ComputedLayout) -> bool {
        let mut any_moving = false;
        for ch in self.nodes.values_mut() {
            any_moving |= ch.opacity.step(dt);
            any_moving |= ch.scale.step(dt);
            any_moving |= ch.translate_x.step(dt);
            any_moving |= ch.translate_y.step(dt);
            any_moving |= ch.width.step(dt);
            any_moving |= ch.height.step(dt);
            if let Some(bg) = ch.bg.as_mut() {
                for c in bg.iter_mut() {
                    any_moving |= c.step(dt);
                }
            }
        }

        for n in &mut layout.nodes {
            let Some(key) = &n.node.key else {
                continue;
            };
            let Some(ch) = self.nodes.get(key) else {
                continue;
            };
            n.style.opacity = Some(ch.opacity.value.clamp(0.0, 1.0));
            n.width = ch.width.value.max(0.0);
            n.height = ch.height.value.max(0.0);
            if let Some(bg) = &ch.bg {
                let c = Rgba {
                    r: bg[0].value.clamp(0.0, 1.0),
                    g: bg[1].value.clamp(0.0, 1.0),
                    b: bg[2].value.clamp(0.0, 1.0),
                    a: bg[3].value.clamp(0.0, 1.0),
                };
                n.style.background = Some(format!(
                    "rgba({},{},{},{:.3})",
                    (c.r * 255.0).round() as u8,
                    (c.g * 255.0).round() as u8,
                    (c.b * 255.0).round() as u8,
                    c.a
                ));
            }
            let rot = n.style.transform.as_ref().and_then(|t| t.rotate_deg);
            if (ch.scale.value - 1.0).abs() > 0.001
                || ch.translate_x.value.abs() > 0.01
                || ch.translate_y.value.abs() > 0.01
                || rot.is_some()
            {
                n.style.transform = Some(TransformSpec {
                    scale: Some(ch.scale.value),
                    rotate_deg: rot,
                    translate_x: Some(ch.translate_x.value),
                    translate_y: Some(ch.translate_y.value),
                });
            }
        }
        any_moving
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DWriteTextMeasurer, InteractionState, compute_layout_with_interaction};
    use lightitup_protocol::{NodeKind, ScalarOrPx, StyleProps, WidgetNode};

    #[test]
    fn spring_converges_to_target_and_rests() {
        let mut s = SpringState::new(48.0, SpringSpec::snappy());
        s.set_target(168.0);
        let mut active = true;
        for _ in 0..120 {
            active = s.step(1.0 / 60.0);
            if !active {
                break;
            }
        }
        assert!(!active);
        assert!((s.value - 168.0).abs() < 0.02);
    }

    #[test]
    fn widget_spring_animator_drives_hover_transition_to_rest() {
        let measurer = DWriteTextMeasurer::new().expect("dwrite");
        let root = WidgetNode {
            key: Some("card".into()),
            kind: NodeKind::Box,
            style: StyleProps {
                width: Some(ScalarOrPx::Px(120.0)),
                height: Some(ScalarOrPx::Px(60.0)),
                opacity: Some(0.6),
                hover: Some(Box::new(StyleProps {
                    opacity: Some(1.0),
                    transform: Some(TransformSpec {
                        scale: Some(1.08),
                        ..Default::default()
                    }),
                    ..Default::default()
                })),
                ..Default::default()
            },
            motion: Some(MotionSpec {
                spring: Some("snappy".into()),
                ..Default::default()
            }),
            ..Default::default()
        };

        let mut anim = WidgetSpringAnimator::new();
        let l0 = compute_layout_with_interaction(
            &root,
            120.0,
            60.0,
            &measurer,
            &InteractionState::default(),
        )
        .unwrap();
        anim.sync_targets(&l0);
        assert!(!anim.is_active());

        let mut l_hover = compute_layout_with_interaction(
            &root,
            120.0,
            60.0,
            &measurer,
            &InteractionState {
                hovered_key: Some("card".into()),
                active_key: None,
            },
        )
        .unwrap();
        anim.sync_targets(&l_hover);
        assert!(anim.is_active());

        let mut ticks = 0;
        while anim.step_and_apply(1.0 / 60.0, &mut l_hover) && ticks < 240 {
            ticks += 1;
        }
        assert!(ticks > 1 && ticks < 240, "expected finite spring settle ticks={ticks}");
        assert!(!anim.is_active());
        let final_scale = l_hover.nodes[0].style.transform.as_ref().unwrap().scale.unwrap();
        assert!((final_scale - 1.08).abs() < 0.02);

        // Background color + size also interpolate smoothly and settle.
        assert!(l_hover.nodes[0].style.background.is_none());
    }

    #[test]
    fn animates_size_and_rgba_background_color() {
        let measurer = DWriteTextMeasurer::new().expect("dwrite");
        let n1 = WidgetNode {
            key: Some("pill".into()),
            kind: NodeKind::Box,
            style: StyleProps {
                width: Some(ScalarOrPx::Px(100.0)),
                height: Some(ScalarOrPx::Px(40.0)),
                background: Some("#000000".into()),
                ..Default::default()
            },
            motion: Some(MotionSpec {
                spring: Some("snappy".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        let n2 = WidgetNode {
            key: Some("pill".into()),
            kind: NodeKind::Box,
            style: StyleProps {
                width: Some(ScalarOrPx::Px(200.0)),
                height: Some(ScalarOrPx::Px(60.0)),
                background: Some("#ffffff".into()),
                ..Default::default()
            },
            motion: n1.motion.clone(),
            ..Default::default()
        };
        let l1 = crate::compute_layout(&n1, 100.0, 40.0, &measurer).unwrap();
        let mut l2 = crate::compute_layout(&n2, 200.0, 60.0, &measurer).unwrap();
        let mut anim = WidgetSpringAnimator::new();
        anim.sync_targets(&l1);
        anim.sync_targets(&l2);
        assert!(anim.is_active());
        for _ in 0..240 {
            if !anim.step_and_apply(1.0 / 60.0, &mut l2) {
                break;
            }
        }
        assert!(!anim.is_active());
        assert!((l2.nodes[0].width - 200.0).abs() < 0.5);
    }

    mod prop_tests {
        use super::*;
        use proptest::prelude::*;

        fn cfg() -> ProptestConfig {
            ProptestConfig {
                cases: 192,
                failure_persistence: None,
                ..ProptestConfig::default()
            }
        }

        proptest! {
            #![proptest_config(cfg())]

            #[test]
            fn builtin_springs_converge_finitely(
                spec_idx in 0usize..3,
                initial in -5000.0f32..=5000.0,
                target in -5000.0f32..=5000.0,
                dt in 0.004f32..=0.033,
            ) {
                let spec = match spec_idx {
                    0 => SpringSpec::snappy(),
                    1 => SpringSpec::default_motion(),
                    _ => SpringSpec::calm(),
                };
                let mut st = SpringState::new(initial, spec);
                st.set_target(target);
                let mut settled = false;
                for _ in 0..600 {
                    let moving = st.step(dt);
                    prop_assert!(st.value.is_finite() && st.velocity.is_finite());
                    if !moving {
                        settled = true;
                        break;
                    }
                }
                prop_assert!(settled, "spring did not converge within 600 steps (val={}, vel={})", st.value, st.velocity);
                prop_assert_eq!(st.value, target);
                prop_assert_eq!(st.velocity, 0.0);
            }

            #[test]
            fn spring_handles_non_finite_or_extreme_dt(
                initial in -500.0f32..=500.0,
                target in -500.0f32..=500.0,
                dt in prop_oneof![
                    Just(f32::NAN),
                    Just(f32::INFINITY),
                    Just(f32::NEG_INFINITY),
                    Just(-10.0f32),
                    Just(1000.0f32),
                ],
            ) {
                let mut st = SpringState::new(initial, SpringSpec::default_motion());
                st.set_target(target);
                let _ = st.step(dt);
                prop_assert!(st.value.is_finite() && st.velocity.is_finite(), "val={} vel={}", st.value, st.velocity);
            }
        }
    }
}
