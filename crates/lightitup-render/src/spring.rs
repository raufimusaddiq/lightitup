use std::collections::HashMap;

use lightitup_protocol::{MotionSpec, TransformSpec};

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
        let dt = dt.clamp(0.0, 0.05);
        let disp = self.value - self.target;
        let force = -self.spec.stiffness * disp - self.spec.damping * self.velocity;
        self.velocity += force * dt;
        self.value += self.velocity * dt;

        if (self.value - self.target).abs() < 0.01 && self.velocity.abs() < 0.05 {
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

            if let Some(entry) = self.nodes.get_mut(key) {
                entry.opacity.spec = spec;
                entry.scale.spec = spec;
                entry.translate_x.spec = spec;
                entry.translate_y.spec = spec;
                entry.opacity.set_target(target_opacity);
                entry.scale.set_target(target_scale);
                entry.translate_x.set_target(target_tx);
                entry.translate_y.set_target(target_ty);
            } else {
                self.nodes.insert(
                    key.clone(),
                    NodeSprings {
                        opacity: SpringState::new(target_opacity, spec),
                        scale: SpringState::new(target_scale, spec),
                        translate_x: SpringState::new(target_tx, spec),
                        translate_y: SpringState::new(target_ty, spec),
                    },
                );
            }
        }
        self.nodes.retain(|k, _| active_keys.contains(k));
    }

    pub fn is_active(&self) -> bool {
        self.nodes.values().any(|s| {
            (s.opacity.value - s.opacity.target).abs() >= 0.005
                || s.opacity.velocity.abs() >= 0.02
                || (s.scale.value - s.scale.target).abs() >= 0.005
                || s.scale.velocity.abs() >= 0.02
                || (s.translate_x.value - s.translate_x.target).abs() >= 0.02
                || s.translate_x.velocity.abs() >= 0.05
                || (s.translate_y.value - s.translate_y.target).abs() >= 0.02
                || s.translate_y.velocity.abs() >= 0.05
        })
    }

    pub fn step_and_apply(&mut self, dt: f32, layout: &mut ComputedLayout) -> bool {
        let mut any_moving = false;
        for ch in self.nodes.values_mut() {
            any_moving |= ch.opacity.step(dt);
            any_moving |= ch.scale.step(dt);
            any_moving |= ch.translate_x.step(dt);
            any_moving |= ch.translate_y.step(dt);
        }

        for n in &mut layout.nodes {
            let Some(key) = &n.node.key else {
                continue;
            };
            let Some(ch) = self.nodes.get(key) else {
                continue;
            };
            n.style.opacity = Some(ch.opacity.value.clamp(0.0, 1.0));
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
    }
}
