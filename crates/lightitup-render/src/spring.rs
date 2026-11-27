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

#[cfg(test)]
mod tests {
    use super::*;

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
}
