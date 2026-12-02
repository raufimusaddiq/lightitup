//! Column-major matrix math, three.js-compatible transforms (Euler XYZ), camera projection, AABBs.

use lightitup_protocol::{Camera3dSpec, CameraKind, Diagnostic, Transform3dSpec};

pub(crate) type M4 = [[f32; 4]; 4];

pub(crate) const IDENTITY: M4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

pub(crate) fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(crate) fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub(crate) fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn norm3(v: [f32; 3]) -> [f32; 3] {
    let len = dot3(v, v).sqrt();
    if len.is_finite() && len > 1e-6 { [v[0] / len, v[1] / len, v[2] / len] } else { [0.0, 1.0, 0.0] }
}

pub(crate) fn mat4_mul(a: &M4, b: &M4) -> M4 {
    let mut out = [[0.0f32; 4]; 4];
    for c in 0..4 {
        for r in 0..4 {
            out[c][r] = (0..4).map(|k| a[k][r] * b[c][k]).sum();
        }
    }
    out
}

/// General 4×4 inverse (cofactor expansion); singular matrices return identity.
pub(crate) fn mat4_inverse(m: &M4) -> M4 {
    let a: Vec<f32> = m.iter().flatten().copied().collect(); // column-major
    let mut inv = [0.0f32; 16];
    inv[0] = a[5] * a[10] * a[15] - a[5] * a[11] * a[14] - a[9] * a[6] * a[15] + a[9] * a[7] * a[14] + a[13] * a[6] * a[11] - a[13] * a[7] * a[10];
    inv[4] = -a[4] * a[10] * a[15] + a[4] * a[11] * a[14] + a[8] * a[6] * a[15] - a[8] * a[7] * a[14] - a[12] * a[6] * a[11] + a[12] * a[7] * a[10];
    inv[8] = a[4] * a[9] * a[15] - a[4] * a[11] * a[13] - a[8] * a[5] * a[15] + a[8] * a[7] * a[13] + a[12] * a[5] * a[11] - a[12] * a[7] * a[9];
    inv[12] = -a[4] * a[9] * a[14] + a[4] * a[10] * a[13] + a[8] * a[5] * a[14] - a[8] * a[6] * a[13] - a[12] * a[5] * a[10] + a[12] * a[6] * a[9];
    inv[1] = -a[1] * a[10] * a[15] + a[1] * a[11] * a[14] + a[9] * a[2] * a[15] - a[9] * a[3] * a[14] - a[13] * a[2] * a[11] + a[13] * a[3] * a[10];
    inv[5] = a[0] * a[10] * a[15] - a[0] * a[11] * a[14] - a[8] * a[2] * a[15] + a[8] * a[3] * a[14] + a[12] * a[2] * a[11] - a[12] * a[3] * a[10];
    inv[9] = -a[0] * a[9] * a[15] + a[0] * a[11] * a[13] + a[8] * a[1] * a[15] - a[8] * a[3] * a[13] - a[12] * a[1] * a[11] + a[12] * a[3] * a[9];
    inv[13] = a[0] * a[9] * a[14] - a[0] * a[10] * a[13] - a[8] * a[1] * a[14] + a[8] * a[2] * a[13] + a[12] * a[1] * a[10] - a[12] * a[2] * a[9];
    inv[2] = a[1] * a[6] * a[15] - a[1] * a[7] * a[14] - a[5] * a[2] * a[15] + a[5] * a[3] * a[14] + a[13] * a[2] * a[7] - a[13] * a[3] * a[6];
    inv[6] = -a[0] * a[6] * a[15] + a[0] * a[7] * a[14] + a[4] * a[2] * a[15] - a[4] * a[3] * a[14] - a[12] * a[2] * a[7] + a[12] * a[3] * a[6];
    inv[10] = a[0] * a[5] * a[15] - a[0] * a[7] * a[13] - a[4] * a[1] * a[15] + a[4] * a[3] * a[13] + a[12] * a[1] * a[7] - a[12] * a[3] * a[5];
    inv[14] = -a[0] * a[5] * a[14] + a[0] * a[6] * a[13] + a[4] * a[1] * a[14] - a[4] * a[2] * a[13] - a[12] * a[1] * a[6] + a[12] * a[2] * a[5];
    inv[3] = -a[1] * a[6] * a[11] + a[1] * a[7] * a[10] + a[5] * a[2] * a[11] - a[5] * a[3] * a[10] - a[9] * a[2] * a[7] + a[9] * a[3] * a[6];
    inv[7] = a[0] * a[6] * a[11] - a[0] * a[7] * a[10] - a[4] * a[2] * a[11] + a[4] * a[3] * a[10] + a[8] * a[2] * a[7] - a[8] * a[3] * a[6];
    inv[11] = -a[0] * a[5] * a[11] + a[0] * a[7] * a[9] + a[4] * a[1] * a[11] - a[4] * a[3] * a[9] - a[8] * a[1] * a[7] + a[8] * a[3] * a[5];
    inv[15] = a[0] * a[5] * a[10] - a[0] * a[6] * a[9] - a[4] * a[1] * a[10] + a[4] * a[2] * a[9] + a[8] * a[1] * a[6] - a[8] * a[2] * a[5];
    let det = a[0] * inv[0] + a[1] * inv[4] + a[2] * inv[8] + a[3] * inv[12];
    // NaN/Inf determinants must never leak through: `NaN < 1e-20` is false.
    if !det.is_finite() || det.abs() < 1e-20 {
        return IDENTITY;
    }
    let s = 1.0 / det;
    let out = [
        [inv[0] * s, inv[1] * s, inv[2] * s, inv[3] * s],
        [inv[4] * s, inv[5] * s, inv[6] * s, inv[7] * s],
        [inv[8] * s, inv[9] * s, inv[10] * s, inv[11] * s],
        [inv[12] * s, inv[13] * s, inv[14] * s, inv[15] * s],
    ];
    // Cofactor arithmetic can still overflow to Inf for extreme finite inputs.
    if out.iter().flatten().all(|v| v.is_finite()) { out } else { IDENTITY }
}

pub(crate) fn transform_point(m: &M4, p: [f32; 3]) -> [f32; 3] {
    [
        m[0][0] * p[0] + m[1][0] * p[1] + m[2][0] * p[2] + m[3][0],
        m[0][1] * p[0] + m[1][1] * p[1] + m[2][1] * p[2] + m[3][1],
        m[0][2] * p[0] + m[1][2] * p[1] + m[2][2] * p[2] + m[3][2],
    ]
}

/// three.js Euler order `XYZ`: R = Rx · Ry · Rz (column-major 3×3).
pub(crate) fn mat3_rot_xyz(rot_deg: [f32; 3]) -> [[f32; 3]; 3] {
    let (a, b) = (rot_deg[0].to_radians().cos(), rot_deg[0].to_radians().sin());
    let (c, d) = (rot_deg[1].to_radians().cos(), rot_deg[1].to_radians().sin());
    let (e, f) = (rot_deg[2].to_radians().cos(), rot_deg[2].to_radians().sin());
    let (ae, af, be, bf) = (a * e, a * f, b * e, b * f);
    // Rows of three.js `makeRotationFromEuler` (XYZ), transposed into columns.
    let rows = [[c * e, -c * f, d], [af + be * d, ae - bf * d, -b * c], [bf - ae * d, be + af * d, a * c]];
    [[rows[0][0], rows[1][0], rows[2][0]], [rows[0][1], rows[1][1], rows[2][1]], [rows[0][2], rows[1][2], rows[2][2]]]
}

pub(crate) fn mat4_trs(pos: [f32; 3], rot_deg: [f32; 3], scale: [f32; 3]) -> M4 {
    let r = mat3_rot_xyz(rot_deg);
    [
        [r[0][0] * scale[0], r[0][1] * scale[0], r[0][2] * scale[0], 0.0],
        [r[1][0] * scale[1], r[1][1] * scale[1], r[1][2] * scale[1], 0.0],
        [r[2][0] * scale[2], r[2][1] * scale[2], r[2][2] * scale[2], 0.0],
        [pos[0], pos[1], pos[2], 1.0],
    ]
}

/// World matrix for a mesh nested in group transforms (outermost first).
pub(crate) fn world_matrix(parents: &[Transform3dSpec], pos: [f32; 3], rot_deg: [f32; 3], scale: [f32; 3]) -> M4 {
    let mut m = IDENTITY;
    for p in parents {
        m = mat4_mul(&m, &mat4_trs(p.position, p.rotation_deg, p.scale));
    }
    mat4_mul(&m, &mat4_trs(pos, rot_deg, scale))
}

pub(crate) fn is_finite_m4(m: &M4) -> bool {
    m.iter().flatten().all(|v| v.is_finite())
}

/// Inverse-transpose of the upper 3×3 (columns, padded to vec4) for transforming normals.
/// Degenerate (zero-scale) matrices fall back to the plain 3×3.
pub(crate) fn normal_matrix(m: &M4) -> [[f32; 4]; 3] {
    let a = [[m[0][0], m[0][1], m[0][2]], [m[1][0], m[1][1], m[1][2]], [m[2][0], m[2][1], m[2][2]]];
    // Columns of inverse-transpose = cofactor columns / det.
    let c0 = cross3(a[1], a[2]);
    let c1 = cross3(a[2], a[0]);
    let c2 = cross3(a[0], a[1]);
    let det = dot3(a[0], c0);
    let s = if det.abs() > 1e-12 { 1.0 / det } else { return [[a[0][0], a[0][1], a[0][2], 0.0], [a[1][0], a[1][1], a[1][2], 0.0], [a[2][0], a[2][1], a[2][2], 0.0]] };
    [[c0[0] * s, c0[1] * s, c0[2] * s, 0.0], [c1[0] * s, c1[1] * s, c1[2] * s, 0.0], [c2[0] * s, c2[1] * s, c2[2] * s, 0.0]]
}

pub(crate) struct ResolvedCamera {
    pub view_proj: M4,
    pub position: [f32; 3],
}

fn sanitize_vec3(v: [f32; 3], fallback: [f32; 3]) -> [f32; 3] {
    if v.iter().all(|x| x.is_finite()) { v } else { fallback }
}

fn look_at(eye: [f32; 3], target: [f32; 3], up: [f32; 3]) -> M4 {
    let f = {
        let d = sub3(target, eye);
        if dot3(d, d) < 1e-12 || !d.iter().all(|x| x.is_finite()) {
            [0.0, 0.0, -1.0]
        } else {
            norm3(d)
        }
    };
    let mut r = cross3(f, up);
    if dot3(r, r) < 1e-6 || !r.iter().all(|x| x.is_finite()) {
        let fallback_up = if f[1].abs() < 0.99 { [0.0, 1.0, 0.0] } else { [0.0, 0.0, 1.0] };
        r = cross3(f, fallback_up);
    }
    let r = norm3(r);
    let u = cross3(r, f);
    [
        [r[0], u[0], -f[0], 0.0],
        [r[1], u[1], -f[1], 0.0],
        [r[2], u[2], -f[2], 0.0],
        [-dot3(r, eye), -dot3(u, eye), dot3(f, eye), 1.0],
    ]
}

/// Right-handed look-at + WebGPU (0..1 depth) projection with three.js camera semantics.
/// `fit` keeps the viewing direction and moves the camera so the selected meshes fill the view.
pub(crate) fn resolve_camera(cam: &Camera3dSpec, aspect: f32, bounds: &[(Option<&str>, Aabb)], diags: &mut Vec<Diagnostic>) -> ResolvedCamera {
    let aspect = if aspect.is_finite() { aspect.clamp(0.01, 100.0) } else { 1.0 };
    let (mut position, mut target) = (
        sanitize_vec3(cam.position, [0.0, 0.0, 5.0]),
        sanitize_vec3(cam.target, [0.0, 0.0, 0.0]),
    );
    let up = sanitize_vec3(cam.up, [0.0, 1.0, 0.0]);
    let near = if cam.near.is_finite() { cam.near.clamp(0.001, 1e4) } else { 0.1 };
    let mut far = if cam.far.is_finite() { cam.far.clamp(near * 1.01 + 0.01, 1e6) } else { (near + 100.0).max(near * 2.0) };
    let mut ortho_h = if cam.ortho_height.is_finite() { cam.ortho_height.clamp(1e-4, 1e6) } else { 2.0 };
    let fov = (if cam.fov_deg.is_finite() { cam.fov_deg } else { 50.0 }).clamp(1.0, 170.0).to_radians();
    if let Some(fit) = &cam.fit {
        let unknown: Vec<&str> = fit
            .targets
            .iter()
            .map(String::as_str)
            .filter(|t| !bounds.iter().any(|(k, _)| *k == Some(*t)))
            .collect();
        if !unknown.is_empty() {
            diags.push(
                Diagnostic::warning("unknown_fit_target", format!("camera.fit targets not found: {}", unknown.join(", ")))
                    .with_hint("fit targets are mesh `key`s; omit targets to frame everything")
                    .with_source("camera.fit"),
            );
        }
        let sel = bounds
            .iter()
            .filter(|(k, _)| fit.targets.is_empty() || k.is_some_and(|k| fit.targets.iter().any(|t| t == k)))
            .map(|(_, b)| *b)
            .reduce(Aabb::union);
        if let Some(b) = sel {
            let center = [(b.min[0] + b.max[0]) * 0.5, (b.min[1] + b.max[1]) * 0.5, (b.min[2] + b.max[2]) * 0.5];
            let r = (dot3(sub3(b.max, b.min), sub3(b.max, b.min))).sqrt().max(2e-3) * 0.5;
            let f = {
                let d = sub3(target, position);
                if dot3(d, d) < 1e-12 || !d.iter().all(|x| x.is_finite()) {
                    [0.0, 0.0, -1.0]
                } else {
                    norm3(d)
                }
            };
            let pad = 1.0 + fit.padding.max(0.0);
            let dist = match cam.kind {
                CameraKind::Perspective => {
                    let hfov = 2.0 * ((fov * 0.5).tan() * aspect).atan();
                    r * pad / (fov.min(hfov) * 0.5).sin()
                }
                CameraKind::Orthographic => {
                    ortho_h = 2.0 * r * pad * (1.0 / aspect).max(1.0);
                    r * 2.0 + near + 1.0
                }
            };
            position = [center[0] - f[0] * dist, center[1] - f[1] * dist, center[2] - f[2] * dist];
            target = center;
            far = far.max(dist + r * 2.0 + 1.0);
        }
    }
    let view = look_at(position, target, up);
    let proj = match cam.kind {
        CameraKind::Perspective => {
            let y = 1.0 / (fov * 0.5).tan();
            [[y / aspect, 0.0, 0.0, 0.0], [0.0, y, 0.0, 0.0], [0.0, 0.0, far / (near - far), -1.0], [0.0, 0.0, far * near / (near - far), 0.0]]
        }
        CameraKind::Orthographic => {
            let (hh, hw) = (ortho_h * 0.5, ortho_h * 0.5 * aspect);
            [[1.0 / hw, 0.0, 0.0, 0.0], [0.0, 1.0 / hh, 0.0, 0.0], [0.0, 0.0, 1.0 / (near - far), 0.0], [0.0, 0.0, near / (near - far), 1.0]]
        }
    };
    ResolvedCamera { view_proj: mat4_mul(&proj, &view), position }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Aabb {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl Aabb {
    pub fn from_points(pts: impl IntoIterator<Item = [f32; 3]>) -> Option<Aabb> {
        let mut it = pts.into_iter();
        let first = it.next()?;
        Some(it.fold(Aabb { min: first, max: first }, |b, p| Aabb {
            min: [b.min[0].min(p[0]), b.min[1].min(p[1]), b.min[2].min(p[2])],
            max: [b.max[0].max(p[0]), b.max[1].max(p[1]), b.max[2].max(p[2])],
        }))
    }

    pub fn transform(&self, m: &M4) -> Aabb {
        let (a, b) = (self.min, self.max);
        let corners = (0..8).map(|i| transform_point(m, [if i & 1 == 0 { a[0] } else { b[0] }, if i & 2 == 0 { a[1] } else { b[1] }, if i & 4 == 0 { a[2] } else { b[2] }]));
        Aabb::from_points(corners).unwrap_or(*self)
    }

    pub fn union(self, o: Aabb) -> Aabb {
        Aabb {
            min: [self.min[0].min(o.min[0]), self.min[1].min(o.min[1]), self.min[2].min(o.min[2])],
            max: [self.max[0].max(o.max[0]), self.max[1].max(o.max[1]), self.max[2].max(o.max[2])],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn euler_xyz_matches_three_js_order() {
        // three.js: Euler(90°, 0, 90°) 'XYZ' maps +X → +Z... verify via R = Rx·Ry·Rz on unit X.
        let r = mat3_rot_xyz([90.0, 0.0, 90.0]);
        let m = [[r[0][0], r[0][1], r[0][2], 0.0], [r[1][0], r[1][1], r[1][2], 0.0], [r[2][0], r[2][1], r[2][2], 0.0], [0.0, 0.0, 0.0, 1.0]];
        let x = transform_point(&m, [1.0, 0.0, 0.0]);
        // Rz(90) takes X→Y, then Rx(90) takes Y→Z.
        assert!((x[2] - 1.0).abs() < 1e-5 && x[0].abs() < 1e-5 && x[1].abs() < 1e-5, "{x:?}");
    }

    #[test]
    fn inverse_round_trips() {
        let m = mat4_mul(&mat4_trs([1.0, -2.0, 3.0], [10.0, 20.0, 30.0], [2.0, 0.5, 1.5]), &IDENTITY);
        let i = mat4_mul(&m, &mat4_inverse(&m));
        for c in 0..4 {
            for r in 0..4 {
                assert!((i[c][r] - if c == r { 1.0 } else { 0.0 }).abs() < 1e-4);
            }
        }
    }

    #[test]
    fn normal_matrix_handles_non_uniform_scale() {
        let m = mat4_trs([0.0; 3], [0.0, 0.0, 45.0], [2.0, 1.0, 1.0]);
        let n = normal_matrix(&m);
        // Normal of the surface x = y (before transform) stays perpendicular to the transformed tangent.
        let t = transform_point(&m, [1.0, -1.0, 0.0]);
        let nn = [n[0][0] + n[1][0], n[0][1] + n[1][1], n[0][2] + n[1][2]];
        assert!(dot3(t, nn).abs() < 1e-4);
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

        fn vec3_range(lo: f32, hi: f32) -> impl Strategy<Value = [f32; 3]> {
            [lo..=hi, lo..=hi, lo..=hi]
        }

        fn nonzero_scale() -> impl Strategy<Value = [f32; 3]> {
            let axis = prop_oneof![0.15f32..=12.0, -12.0f32..=-0.15];
            [axis.clone(), axis.clone(), axis]
        }

        fn any_f32_edge() -> impl Strategy<Value = f32> {
            prop_oneof![
                Just(0.0f32),
                Just(-0.0f32),
                Just(f32::NAN),
                Just(f32::INFINITY),
                Just(f32::NEG_INFINITY),
                Just(1e-9f32),
                -1000.0f32..=1000.0,
            ]
        }

        proptest! {
            #![proptest_config(cfg())]

            #[test]
            fn trs_inverse_round_trips(
                t in vec3_range(-50.0, 50.0),
                r in vec3_range(-720.0, 720.0),
                s in nonzero_scale(),
                p in vec3_range(-20.0, 20.0),
            ) {
                let m = mat4_trs(t, r, s);
                let inv = mat4_inverse(&m);
                let prod = mat4_mul(&m, &inv);
                for c in 0..4 {
                    for row in 0..4 {
                        let expect = if c == row { 1.0 } else { 0.0 };
                        prop_assert!((prod[c][row] - expect).abs() < 5e-3, "prod[{c}][{row}] = {}", prod[c][row]);
                    }
                }
                let round = transform_point(&inv, transform_point(&m, p));
                for k in 0..3 {
                    prop_assert!((round[k] - p[k]).abs() < 2e-2, "p={p:?} -> {round:?}");
                }
            }

            #[test]
            fn normal_matrix_preserves_orthogonality(
                t in vec3_range(-20.0, 20.0),
                rot in vec3_range(-360.0, 360.0),
                s in nonzero_scale(),
                dir in vec3_range(-5.0, 5.0),
                aux in vec3_range(-5.0, 5.0),
            ) {
                prop_assume!(dot3(dir, dir) > 1e-3);
                let n = norm3(dir);
                let tan_raw = cross3(n, aux);
                prop_assume!(dot3(tan_raw, tan_raw) > 1e-4);
                let tangent = norm3(tan_raw);

                let m = mat4_trs(t, rot, s);
                let nm = normal_matrix(&m);
                let tp = sub3(transform_point(&m, tangent), transform_point(&m, [0.0; 3]));
                let np = [
                    nm[0][0] * n[0] + nm[1][0] * n[1] + nm[2][0] * n[2],
                    nm[0][1] * n[0] + nm[1][1] * n[1] + nm[2][1] * n[2],
                    nm[0][2] * n[0] + nm[1][2] * n[1] + nm[2][2] * n[2],
                ];
                let scale_tol = 2e-3 * (dot3(tp, tp).sqrt() * dot3(np, np).sqrt()).max(1e-4);
                prop_assert!(dot3(tp, np).abs() < scale_tol, "dot={} tol={scale_tol}", dot3(tp, np));
            }

            #[test]
            fn resolve_camera_finite_even_on_degenerate_inputs(
                pos in [any_f32_edge(), any_f32_edge(), any_f32_edge()],
                tgt in [any_f32_edge(), any_f32_edge(), any_f32_edge()],
                up in [any_f32_edge(), any_f32_edge(), any_f32_edge()],
                fov_deg in any_f32_edge(),
                near in any_f32_edge(),
                far in any_f32_edge(),
                aspect in any_f32_edge(),
                ortho in any::<bool>(),
                with_fit in any::<bool>(),
            ) {
                let spec = Camera3dSpec {
                    position: pos,
                    target: tgt,
                    up,
                    fov_deg,
                    near,
                    far,
                    kind: if ortho { CameraKind::Orthographic } else { CameraKind::Perspective },
                    ortho_height: near,
                    fit: with_fit.then(lightitup_protocol::CameraFit::default),
                };
                let bounds = [(Some("a"), Aabb { min: [-1.0; 3], max: [1.0; 3] })];
                let mut diags = Vec::new();
                let res = resolve_camera(&spec, aspect, &bounds, &mut diags);
                prop_assert!(is_finite_m4(&res.view_proj), "non-finite view_proj: {:?}", res.view_proj);
                prop_assert!(res.position.iter().all(|v| v.is_finite()), "non-finite position: {:?}", res.position);
            }

            #[test]
            fn aabb_union_and_transform_contain_all_corners(
                min_a in vec3_range(-10.0, 0.0),
                span_a in vec3_range(0.05, 10.0),
                min_b in vec3_range(-10.0, 0.0),
                span_b in vec3_range(0.05, 10.0),
                t in vec3_range(-15.0, 15.0),
                r in vec3_range(-180.0, 180.0),
                s in vec3_range(0.1, 5.0),
            ) {
                let a = Aabb { min: min_a, max: [min_a[0] + span_a[0], min_a[1] + span_a[1], min_a[2] + span_a[2]] };
                let b = Aabb { min: min_b, max: [min_b[0] + span_b[0], min_b[1] + span_b[1], min_b[2] + span_b[2]] };
                prop_assert_eq!(a.union(b), b.union(a));
                let u = a.union(b);
                for k in 0..3 {
                    prop_assert!(u.min[k] <= a.min[k] && u.min[k] <= b.min[k]);
                    prop_assert!(u.max[k] >= a.max[k] && u.max[k] >= b.max[k]);
                }
                let m = mat4_trs(t, r, [s[0], s[1], s[2]]);
                let tb = a.transform(&m);
                for i in 0..8 {
                    let c = transform_point(&m, [
                        if i & 1 == 0 { a.min[0] } else { a.max[0] },
                        if i & 2 == 0 { a.min[1] } else { a.max[1] },
                        if i & 4 == 0 { a.min[2] } else { a.max[2] },
                    ]);
                    for k in 0..3 {
                        prop_assert!(c[k] >= tb.min[k] - 1e-4 && c[k] <= tb.max[k] + 1e-4);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod bend_conformance {
    use super::*;

    fn mat(vals: [f32; 16]) -> M4 {
        [
            [vals[0], vals[1], vals[2], vals[3]],
            [vals[4], vals[5], vals[6], vals[7]],
            [vals[8], vals[9], vals[10], vals[11]],
            [vals[12], vals[13], vals[14], vals[15]],
        ]
    }

    fn approx_eq(a: &M4, b: &M4, tol: f32) -> bool {
        a.iter().flatten().zip(b.iter().flatten()).all(|(x, y)| (x - y).abs() <= tol)
    }

    #[test]
    fn inverse_nan_det_returns_identity() {
        let mut m = IDENTITY;
        m[1][1] = f32::NAN;
        assert_eq!(mat4_inverse(&m), IDENTITY, "NaN determinant must fall back to IDENTITY");

        let all_nan = mat([f32::NAN; 16]);
        assert_eq!(mat4_inverse(&all_nan), IDENTITY);
    }

    #[test]
    fn inverse_inf_det_returns_identity() {
        let mut m = IDENTITY;
        m[0][0] = f32::INFINITY;
        assert_eq!(mat4_inverse(&m), IDENTITY, "Inf determinant must fall back to IDENTITY");

        let mut m = IDENTITY;
        m[2][2] = f32::NEG_INFINITY;
        assert_eq!(mat4_inverse(&m), IDENTITY);
    }

    #[test]
    fn inverse_tiny_det_returns_identity() {
        let m = mat4_trs([0.0; 3], [0.0; 3], [1e-8, 1e-8, 1e-8]);
        assert!(mat4_inverse(&m) == IDENTITY, "|det| < 1e-20 must fall back to IDENTITY");
    }

    #[test]
    fn inverse_is_always_finite() {
        let mut candidates = vec![
            mat([f32::NAN; 16]),
            mat([f32::INFINITY; 16]),
            mat([f32::NEG_INFINITY; 16]),
            mat([1e38; 16]),
            mat([0.0; 16]),
        ];
        let mut m = IDENTITY;
        m[0][1] = f32::NAN;
        candidates.push(m);
        let mut m = mat4_trs([1.0, -2.0, 3.0], [10.0, 20.0, 30.0], [2.0, 0.5, 1.5]);
        m[3][0] = f32::INFINITY;
        candidates.push(m);
        candidates.push(mat4_mul(
            &mat4_trs([1e30; 3], [1.0, 2.0, 3.0], [1e30; 3]),
            &mat4_trs([-1e30; 3], [0.0; 3], [1e-30; 3]),
        ));
        for (i, m) in candidates.iter().enumerate() {
            let inv = mat4_inverse(m);
            assert!(is_finite_m4(&inv), "inverse {i} leaked a non-finite value: {inv:?}");
        }
    }

    #[test]
    fn matrix_identity_laws() {
        let candidates = [
            mat4_trs([0.0; 3], [0.0; 3], [1.0; 3]),
            mat4_trs([1.0, -2.0, 3.0], [10.0, 20.0, 30.0], [2.0, 0.5, 1.5]),
            mat4_trs([-4.0, 8.0, 0.25], [-90.0, 45.0, 180.0], [1e-3, 3.0, 7.0]),
        ];
        for m in candidates {
            assert!(approx_eq(&mat4_mul(&IDENTITY, &m), &m, 0.0), "I·M != M");
            assert!(approx_eq(&mat4_mul(&m, &IDENTITY), &m, 0.0), "M·I != M");
        }
    }

    #[test]
    fn aabb_union_is_a_join_semilattice() {
        let boxes = [
            Aabb { min: [-1.0, -2.0, -3.0], max: [4.0, 5.0, 6.0] },
            Aabb { min: [0.0; 3], max: [0.0; 3] },
            Aabb { min: [-10.0, 2.0, -0.5], max: [-9.0, 3.0, 0.5] },
            Aabb { min: [7.0, -8.0, 9.0], max: [7.5, -7.5, 9.5] },
        ];
        for a in boxes {
            for b in boxes {
                assert_eq!(a.union(b), b.union(a), "union is not commutative");
                for c in boxes {
                    assert_eq!(a.union(b).union(c), a.union(b.union(c)), "union is not associative");
                }
                assert_eq!(a.union(a), a, "union is not idempotent");
                let u = a.union(b);
                for k in 0..3 {
                    assert!(u.min[k] <= a.min[k] && u.min[k] <= b.min[k], "union does not contain its operands");
                    assert!(u.max[k] >= a.max[k] && u.max[k] >= b.max[k], "union does not contain its operands");
                }
            }
        }
    }
}
