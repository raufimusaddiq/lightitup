//! Shadow maps for directional (orthographic, fitted to shadow-relevant bounds) and spot lights
//! (perspective), sampled with 16-tap Poisson PCF.

use lightitup_protocol::{Light3dSpec, LightKind};

use super::camera::{Aabb, M4, cross3, dot3, mat4_mul, norm3, sub3, transform_point};

pub(crate) const MAX_SHADOW_CASTERS: usize = 2;

/// View-projection (WebGPU depth 0..1) for a shadow-casting light covering `bounds`.
pub(crate) fn light_view_proj(light: &Light3dSpec, bounds: Aabb) -> M4 {
    let finite3 = |v: [f32; 3]| v.iter().all(|x| x.is_finite());
    let bounds = if finite3(bounds.min) && finite3(bounds.max) {
        bounds
    } else {
        Aabb { min: [-1.0; 3], max: [1.0; 3] }
    };
    let light_pos = if finite3(light.position) { light.position } else { [0.0, 5.0, 0.0] };
    let light_target = if finite3(light.target) { light.target } else { [0.0; 3] };
    let angle_deg = if light.angle_deg.is_finite() { light.angle_deg } else { 45.0 };
    let dir = {
        let d = sub3(light_target, light_pos);
        if !finite3(d) || dot3(d, d) < 1e-12 { [0.0, -1.0, 0.0] } else { norm3(d) }
    };
    let center = [
        (bounds.min[0] + bounds.max[0]) * 0.5,
        (bounds.min[1] + bounds.max[1]) * 0.5,
        (bounds.min[2] + bounds.max[2]) * 0.5,
    ];
    let radius = (dot3(sub3(bounds.max, bounds.min), sub3(bounds.max, bounds.min))).sqrt().max(1e-3) * 0.5;
    let eye = match light.kind {
        LightKind::Spot => light_pos,
        _ => [center[0] - dir[0] * radius * 2.0, center[1] - dir[1] * radius * 2.0, center[2] - dir[2] * radius * 2.0],
    };
    let view = look_dir(eye, dir);
    let corners: Vec<[f32; 3]> = (0..8)
        .map(|i| {
            transform_point(
                &view,
                [
                    if i & 1 == 0 { bounds.min[0] } else { bounds.max[0] },
                    if i & 2 == 0 { bounds.min[1] } else { bounds.max[1] },
                    if i & 4 == 0 { bounds.min[2] } else { bounds.max[2] },
                ],
            )
        })
        .collect();
    let ls = Aabb::from_points(corners).expect("8 corners");
    let proj = match light.kind {
        LightKind::Spot => {
            // View space looks down −Z; farthest corner sets the far plane.
            let far = (-ls.min[2]).max(0.2) * 1.05;
            let fov = (angle_deg.clamp(0.5, 89.0) * 2.0).to_radians();
            perspective(fov, 1.0, 0.05, far)
        }
        _ => {
            let pad = |lo: f32, hi: f32| {
                let m = (hi - lo).max(1e-3) * 0.05;
                (lo - m, hi + m)
            };
            let (l, r) = pad(ls.min[0], ls.max[0]);
            let (b, t) = pad(ls.min[1], ls.max[1]);
            let (zn, zf) = pad(-ls.max[2], -ls.min[2]);
            ortho(l, r, b, t, zn.max(1e-3), zf)
        }
    };
    mat4_mul(&proj, &view)
}

fn look_dir(eye: [f32; 3], f: [f32; 3]) -> M4 {
    let up = if f[1].abs() > 0.99 { [0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0] };
    let r = norm3(cross3(f, up));
    let u = cross3(r, f);
    [
        [r[0], u[0], -f[0], 0.0],
        [r[1], u[1], -f[1], 0.0],
        [r[2], u[2], -f[2], 0.0],
        [-dot3(r, eye), -dot3(u, eye), dot3(f, eye), 1.0],
    ]
}

fn ortho(l: f32, r: f32, b: f32, t: f32, n: f32, f: f32) -> M4 {
    [
        [2.0 / (r - l), 0.0, 0.0, 0.0],
        [0.0, 2.0 / (t - b), 0.0, 0.0],
        [0.0, 0.0, 1.0 / (n - f), 0.0],
        [-(r + l) / (r - l), -(t + b) / (t - b), n / (n - f), 1.0],
    ]
}

fn perspective(fov_y: f32, aspect: f32, n: f32, f: f32) -> M4 {
    let y = 1.0 / (fov_y * 0.5).tan();
    [[y / aspect, 0.0, 0.0, 0.0], [0.0, y, 0.0, 0.0], [0.0, 0.0, f / (n - f), -1.0], [0.0, 0.0, f * n / (n - f), 0.0]]
}

#[cfg(test)]
mod tests {
    use super::super::tests::{gpu, px};
    use super::*;
    use lightitup_protocol::{Camera3dSpec, Mesh3dSpec, Scene3dSpec, ToneMapping};

    fn ndc(m: &M4, p: [f32; 3]) -> [f32; 3] {
        let c = [
            m[0][0] * p[0] + m[1][0] * p[1] + m[2][0] * p[2] + m[3][0],
            m[0][1] * p[0] + m[1][1] * p[1] + m[2][1] * p[2] + m[3][1],
            m[0][2] * p[0] + m[1][2] * p[1] + m[2][2] * p[2] + m[3][2],
            m[0][3] * p[0] + m[1][3] * p[1] + m[2][3] * p[2] + m[3][3],
        ];
        [c[0] / c[3], c[1] / c[3], c[2] / c[3]]
    }

    #[test]
    fn directional_projection_contains_bounds() {
        let b = Aabb { min: [-2.0, 0.0, -1.0], max: [2.0, 1.0, 1.0] };
        let l = Light3dSpec { position: [3.0, 5.0, 1.0], ..Default::default() };
        let vp = light_view_proj(&l, b);
        for i in 0..8 {
            let p = [if i & 1 == 0 { b.min[0] } else { b.max[0] }, if i & 2 == 0 { b.min[1] } else { b.max[1] }, if i & 4 == 0 { b.min[2] } else { b.max[2] }];
            let n = ndc(&vp, p);
            assert!(n[0].abs() <= 1.0 && n[1].abs() <= 1.0 && (0.0..=1.0).contains(&n[2]), "{p:?} -> {n:?}");
        }
    }

    /// Box on a ground plane, directional light from +X/+Y, camera straight down.
    fn ground_scene(receive: bool, cast_light: bool) -> Scene3dSpec {
        Scene3dSpec {
            camera: Camera3dSpec { position: [0.0, 6.0, 0.01], fov_deg: 40.0, ..Default::default() },
            ambient_intensity: 0.5,
            lights: vec![Light3dSpec { position: [3.0, 5.0, 0.0], intensity: 3.0, cast_shadow: cast_light, ..Default::default() }],
            meshes: vec![
                Mesh3dSpec { primitive: "box".into(), position: [0.0, 0.25, 0.0], scale: [0.5; 3], cast_shadow: true, ..Default::default() },
                Mesh3dSpec {
                    primitive: "plane".into(),
                    rotation_deg: [-90.0, 0.0, 0.0],
                    width: Some(4.0),
                    height: Some(4.0),
                    receive_shadow: receive,
                    cast_shadow: true,
                    ..Default::default()
                },
            ],
            tone_mapping: ToneMapping::None,
            ..Default::default()
        }
    }

    #[test]
    fn box_casts_shadow_on_ground() {
        let Some(mut r) = gpu() else { return };
        let out = r.render_scene(&ground_scene(true, true), 128, 128).unwrap();
        assert!(super::super::tests::noisy(&out.diagnostics).is_empty(), "{:?}", out.diagnostics);
        // World x = −0.4 lies in the shadow beside the box; x = +1.2 is open ground.
        let shadowed = px(&out.bgra, 128, 52, 64)[2] as f32;
        let lit = px(&out.bgra, 128, 99, 64)[2] as f32;
        assert!(shadowed < lit * 0.6, "shadowed {shadowed} lit {lit}");
    }

    #[test]
    fn receive_shadow_false_ignores_shadow() {
        let Some(mut r) = gpu() else { return };
        let out = r.render_scene(&ground_scene(false, true), 128, 128).unwrap();
        let a = px(&out.bgra, 128, 52, 64)[2] as i32;
        let b = px(&out.bgra, 128, 99, 64)[2] as i32;
        assert!((a - b).abs() <= 3, "{a} vs {b}");
    }

    #[test]
    fn no_shadow_acne_on_self_shadowing_plane() {
        let Some(mut r) = gpu() else { return };
        let mut with = ground_scene(true, true);
        with.meshes.remove(0);
        let mut without = with.clone();
        without.lights[0].cast_shadow = false;
        let a = r.render_scene(&with, 96, 96).unwrap();
        let b = r.render_scene(&without, 96, 96).unwrap();
        let worst = a.bgra.chunks_exact(4).zip(b.bgra.chunks_exact(4)).map(|(x, y)| (x[2] as i32 - y[2] as i32).abs()).max().unwrap();
        assert!(worst <= 2, "self-shadowing plane differs by {worst}");
    }

    #[test]
    fn third_shadow_caster_and_point_shadow_warn() {
        let Some(mut r) = gpu() else { return };
        let mut s = ground_scene(true, true);
        s.lights = vec![Light3dSpec { cast_shadow: true, intensity: 1.0, ..Default::default() }; 3];
        s.lights.push(Light3dSpec { kind: LightKind::Point, cast_shadow: true, ..Default::default() });
        let out = r.render_scene(&s, 32, 32).unwrap();
        assert!(out.diagnostics.iter().any(|d| d.code == "too_many_shadow_casters"), "{:?}", out.diagnostics);
        assert!(out.diagnostics.iter().any(|d| d.code == "unsupported_shadow"));
    }

    #[test]
    fn normal_mapped_receiver_still_shadowed() {
        let Some(mut r) = gpu() else { return };
        let flat = super::super::textures::tests::write_png("shadow_flat_n.png", 1, 1, &[128, 128, 255, 255]);
        let mut s = ground_scene(true, true);
        s.meshes[1].normal_map = Some(flat.to_string_lossy().into());
        let out = r.render_scene(&s, 128, 128).unwrap();
        let shadowed = px(&out.bgra, 128, 52, 64)[2] as f32;
        let lit = px(&out.bgra, 128, 99, 64)[2] as f32;
        assert!(shadowed < lit * 0.6, "normal map must not drop the receive flag: shadowed {shadowed} lit {lit}");
    }

    #[test]
    fn spot_light_casts_shadow() {
        let Some(mut r) = gpu() else { return };
        let mut s = ground_scene(true, true);
        s.lights = vec![Light3dSpec {
            kind: LightKind::Spot,
            position: [3.0, 5.0, 0.0],
            angle_deg: 40.0,
            intensity: 60.0,
            cast_shadow: true,
            ..Default::default()
        }];
        let out = r.render_scene(&s, 128, 128).unwrap();
        let shadowed = px(&out.bgra, 128, 52, 64)[2] as f32;
        let lit = px(&out.bgra, 128, 80, 64)[2] as f32;
        assert!(shadowed < lit * 0.6, "shadowed {shadowed} lit {lit}");
    }

    mod prop_tests {
        use super::*;
        use crate::wgpu_3d::camera::is_finite_m4;
        use proptest::prelude::*;

        fn cfg() -> ProptestConfig {
            ProptestConfig {
                cases: 192,
                failure_persistence: None,
                ..ProptestConfig::default()
            }
        }

        fn vec3(lo: f32, hi: f32) -> impl Strategy<Value = [f32; 3]> {
            [lo..=hi, lo..=hi, lo..=hi]
        }

        proptest! {
            #![proptest_config(cfg())]

            #[test]
            fn directional_light_vp_contains_all_bounds_corners(
                min in vec3(-10.0, 0.0),
                span in vec3(0.05, 12.0),
                pos in vec3(-20.0, 20.0),
                target in vec3(-10.0, 10.0),
            ) {
                let bounds = Aabb { min, max: [min[0] + span[0], min[1] + span[1], min[2] + span[2]] };
                let light = Light3dSpec { position: pos, target, ..Default::default() };
                let vp = light_view_proj(&light, bounds);
                prop_assert!(is_finite_m4(&vp));
                for i in 0..8 {
                    let p = [
                        if i & 1 == 0 { bounds.min[0] } else { bounds.max[0] },
                        if i & 2 == 0 { bounds.min[1] } else { bounds.max[1] },
                        if i & 4 == 0 { bounds.min[2] } else { bounds.max[2] },
                    ];
                    let n = ndc(&vp, p);
                    prop_assert!(
                        n[0].abs() <= 1.02 && n[1].abs() <= 1.02 && (-0.01..=1.01).contains(&n[2]),
                        "corner {p:?} -> ndc {n:?}"
                    );
                }
            }

            #[test]
            fn spot_light_vp_always_finite(
                min in vec3(-5.0, 0.0),
                span in vec3(0.1, 6.0),
                pos in vec3(-15.0, 15.0),
                target in vec3(-5.0, 5.0),
                angle_deg in 0.0f32..=180.0,
            ) {
                let bounds = Aabb { min, max: [min[0] + span[0], min[1] + span[1], min[2] + span[2]] };
                let light = Light3dSpec {
                    kind: LightKind::Spot,
                    position: pos,
                    target,
                    angle_deg,
                    ..Default::default()
                };
                let vp = light_view_proj(&light, bounds);
                prop_assert!(is_finite_m4(&vp));
            }
        }
    }
}

#[cfg(test)]
mod bend_conformance {
    use super::super::camera::is_finite_m4;
    use super::super::tests::gpu;
    use super::*;
    use lightitup_protocol::{Camera3dSpec, Mesh3dSpec, Scene3dSpec, ToneMapping};

    fn ndc(m: &M4, p: [f32; 3]) -> [f32; 3] {
        let c = [
            m[0][0] * p[0] + m[1][0] * p[1] + m[2][0] * p[2] + m[3][0],
            m[0][1] * p[0] + m[1][1] * p[1] + m[2][1] * p[2] + m[3][1],
            m[0][2] * p[0] + m[1][2] * p[1] + m[2][2] * p[2] + m[3][2],
            m[0][3] * p[0] + m[1][3] * p[1] + m[2][3] * p[2] + m[3][3],
        ];
        [c[0] / c[3], c[1] / c[3], c[2] / c[3]]
    }

    #[test]
    fn directional_ortho_maps_all_corners_into_ndc() {
        let bounds = [
            Aabb { min: [-2.0, 0.0, -1.0], max: [2.0, 1.0, 1.0] },
            Aabb { min: [3.0, -3.0, 2.0], max: [5.0, -1.0, 4.0] },
            Aabb { min: [-10.0, -10.0, -10.0], max: [10.0, 10.0, 10.0] },
            Aabb { min: [0.0; 3], max: [0.01; 3] },
        ];
        let lights = [
            Light3dSpec { position: [3.0, 5.0, 1.0], ..Default::default() },
            Light3dSpec { position: [-4.0, 9.0, -7.0], target: [1.0, 0.5, 2.0], ..Default::default() },
            Light3dSpec { position: [0.0, 10.0, 0.0], target: [0.0, -1.0, 0.0], ..Default::default() },
        ];
        for b in bounds {
            for l in &lights {
                let vp = light_view_proj(l, b);
                assert!(is_finite_m4(&vp), "non-finite directional view-proj");
                for i in 0..8 {
                    let p = [
                        if i & 1 == 0 { b.min[0] } else { b.max[0] },
                        if i & 2 == 0 { b.min[1] } else { b.max[1] },
                        if i & 4 == 0 { b.min[2] } else { b.max[2] },
                    ];
                    let n = ndc(&vp, p);
                    assert!(
                        n[0].abs() <= 1.02 && n[1].abs() <= 1.02 && (-0.01..=1.01).contains(&n[2]),
                        "corner {p:?} outside NDC: {n:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn spot_projection_is_finite_for_every_angle() {
        let bounds = Aabb { min: [-2.0, 0.0, -1.0], max: [2.0, 1.0, 1.0] };
        for angle in [0.0, 0.5, 1.0, 45.0, 89.0, 90.0, 120.0, 179.0, 180.0] {
            for pos in [[0.0, 5.0, 3.0], [-8.0, 12.0, -4.0], [0.0, 50.0, 0.0]] {
                let l = Light3dSpec {
                    kind: LightKind::Spot,
                    position: pos,
                    target: [0.0, 0.0, 0.0],
                    angle_deg: angle,
                    ..Default::default()
                };
                assert!(is_finite_m4(&light_view_proj(&l, bounds)), "spot angle {angle} leaked a non-finite matrix");
            }
        }
    }

    #[test]
    fn non_finite_light_inputs_still_project_finitely() {
        let l = Light3dSpec {
            kind: LightKind::Spot,
            position: [f32::NAN, f32::INFINITY, f32::NEG_INFINITY],
            target: [f32::NAN; 3],
            angle_deg: f32::NAN,
            ..Default::default()
        };
        let bounds = Aabb { min: [f32::NAN; 3], max: [f32::INFINITY; 3] };
        assert!(is_finite_m4(&light_view_proj(&l, bounds)));

        let l = Light3dSpec { position: [f32::NAN; 3], target: [f32::INFINITY; 3], ..Default::default() };
        assert!(is_finite_m4(&light_view_proj(&l, Aabb { min: [-1.0; 3], max: [1.0; 3] })));
    }

    #[test]
    fn directional_shadow_caster_still_renders_finite() {
        let Some(mut r) = gpu() else { return };
        let scene = Scene3dSpec {
            camera: Camera3dSpec { position: [0.0, 6.0, 0.01], fov_deg: 40.0, ..Default::default() },
            ambient_intensity: 0.5,
            lights: vec![Light3dSpec { position: [3.0, 5.0, 0.0], intensity: 3.0, cast_shadow: true, ..Default::default() }],
            meshes: vec![
                Mesh3dSpec { primitive: "box".into(), position: [0.0, 0.25, 0.0], scale: [0.5; 3], cast_shadow: true, ..Default::default() },
                Mesh3dSpec { primitive: "plane".into(), rotation_deg: [-90.0, 0.0, 0.0], width: Some(4.0), height: Some(4.0), receive_shadow: true, cast_shadow: true, ..Default::default() },
            ],
            tone_mapping: ToneMapping::None,
            ..Default::default()
        };
        let out = r.render_scene(&scene, 64, 64).expect("render");
        assert!(super::super::tests::noisy(&out.diagnostics).is_empty(), "{:?}", out.diagnostics);
    }
}
