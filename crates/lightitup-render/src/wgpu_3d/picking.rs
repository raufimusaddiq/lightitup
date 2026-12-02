//! CPU 3D picking (ray-triangle intersection) and built-in spherical orbit camera state.

use std::borrow::Cow;

use lightitup_protocol::{Camera3dSpec, PickHit3d, Scene3dSpec};

use super::camera::{
    self, Aabb, IDENTITY, M4, mat4_inverse, mat4_mul, mat4_trs, normal_matrix, resolve_camera,
    transform_point, world_matrix,
};
use super::geometry::{Geometry, Vertex3d, build_custom, build_primitive};
use super::gltf_load::{EvaluatedPose, deform_cpu_part_vertices, evaluate_cpu_pose, load_cpu_model_cached};

/// Spherical orbit camera parameters around `target`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OrbitState {
    pub target: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
}

impl OrbitState {
    pub fn from_camera(cam: &Camera3dSpec) -> Self {
        let (pos, target) = (cam.position, cam.target);
        if !pos.iter().all(|v| v.is_finite()) || !target.iter().all(|v| v.is_finite()) {
            return Self { target: [0.0; 3], yaw: 0.0, pitch: 0.0, distance: 5.0 };
        }
        let dx = pos[0] - target[0];
        let dy = pos[1] - target[1];
        let dz = pos[2] - target[2];
        let distance = (dx * dx + dy * dy + dz * dz).sqrt().max(0.05);
        let yaw = dx.atan2(dz);
        let pitch = (dy / distance).clamp(-1.0, 1.0).asin();
        if !distance.is_finite() || !yaw.is_finite() || !pitch.is_finite() {
            return Self { target: [0.0; 3], yaw: 0.0, pitch: 0.0, distance: 5.0 };
        }
        Self {
            target,
            yaw,
            pitch,
            distance,
        }
    }

    pub fn drag(&mut self, dx: f32, dy: f32) {
        if !dx.is_finite() || !dy.is_finite() {
            return;
        }
        // Recover a previously corrupted state instead of propagating NaN.
        if !self.yaw.is_finite() {
            self.yaw = 0.0;
        }
        if !self.pitch.is_finite() {
            self.pitch = 0.0;
        }
        const SENSITIVITY: f32 = 0.008;
        self.yaw -= dx * SENSITIVITY;
        if !self.yaw.is_finite() {
            self.yaw = 0.0;
        }
        self.pitch = (self.pitch + dy * SENSITIVITY).clamp(-1.54, 1.54);
    }

    pub fn zoom(&mut self, wheel_delta: i32) {
        // A non-finite distance would survive `.clamp`; reset it first.
        if !self.distance.is_finite() {
            self.distance = 5.0;
        }
        let steps = wheel_delta as f32 / 120.0;
        self.distance = (self.distance * 0.9f32.powf(steps)).clamp(0.15, 200.0);
        if !self.distance.is_finite() {
            self.distance = 0.15;
        }
    }

    pub fn position(&self) -> [f32; 3] {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        [
            self.target[0] + self.distance * cp * sy,
            self.target[1] + self.distance * sp,
            self.target[2] + self.distance * cp * cy,
        ]
    }
}

/// Applies `orbit` coordinates onto a scene camera specification.
pub fn apply_orbit_to_camera(cam: &mut Camera3dSpec, orbit: &OrbitState) {
    cam.position = orbit.position();
    cam.target = orbit.target;
    cam.fit = None;
}

fn transform_point4(m: &M4, p: [f32; 4]) -> [f32; 3] {
    let x = m[0][0] * p[0] + m[1][0] * p[1] + m[2][0] * p[2] + m[3][0] * p[3];
    let y = m[0][1] * p[0] + m[1][1] * p[1] + m[2][1] * p[2] + m[3][1] * p[3];
    let z = m[0][2] * p[0] + m[1][2] * p[1] + m[2][2] * p[2] + m[3][2] * p[3];
    let w = m[0][3] * p[0] + m[1][3] * p[1] + m[2][3] * p[2] + m[3][3] * p[3];
    if w.abs() > 1e-8 {
        [x / w, y / w, z / w]
    } else {
        [x, y, z]
    }
}

fn transform_vec3(m: &M4, v: [f32; 3]) -> [f32; 3] {
    [
        m[0][0] * v[0] + m[1][0] * v[1] + m[2][0] * v[2],
        m[0][1] * v[0] + m[1][1] * v[1] + m[2][1] * v[2],
        m[0][2] * v[0] + m[1][2] * v[1] + m[2][2] * v[2],
    ]
}

fn transform_normal(nmat: &[[f32; 4]; 3], n: [f32; 3]) -> [f32; 3] {
    let tx = nmat[0][0] * n[0] + nmat[1][0] * n[1] + nmat[2][0] * n[2];
    let ty = nmat[0][1] * n[0] + nmat[1][1] * n[1] + nmat[2][1] * n[2];
    let tz = nmat[0][2] * n[0] + nmat[1][2] * n[1] + nmat[2][2] * n[2];
    camera::norm3([tx, ty, tz])
}

fn ray_aabb(orig: [f32; 3], dir: [f32; 3], aabb: &Aabb, max_t: f32) -> bool {
    let mut tmin = 0.0f32;
    let mut tmax = max_t;
    for i in 0..3 {
        if dir[i].abs() < 1e-8 {
            if orig[i] < aabb.min[i] || orig[i] > aabb.max[i] {
                return false;
            }
        } else {
            let inv = 1.0 / dir[i];
            let mut t0 = (aabb.min[i] - orig[i]) * inv;
            let mut t1 = (aabb.max[i] - orig[i]) * inv;
            if t0 > t1 {
                std::mem::swap(&mut t0, &mut t1);
            }
            tmin = tmin.max(t0);
            tmax = tmax.min(t1);
            if tmin > tmax {
                return false;
            }
        }
    }
    true
}

/// Möller–Trumbore ray-triangle intersection returning `(t_local, face_normal_local)`.
fn ray_triangle(
    orig: [f32; 3],
    dir: [f32; 3],
    v0: [f32; 3],
    v1: [f32; 3],
    v2: [f32; 3],
) -> Option<(f32, [f32; 3])> {
    let e1 = camera::sub3(v1, v0);
    let e2 = camera::sub3(v2, v0);
    let pvec = camera::cross3(dir, e2);
    let det = camera::dot3(e1, pvec);
    if !det.is_finite() || det.abs() < 1e-7 {
        return None;
    }
    let inv_det = 1.0 / det;
    let tvec = camera::sub3(orig, v0);
    let u = camera::dot3(tvec, pvec) * inv_det;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let qvec = camera::cross3(tvec, e1);
    let v = camera::dot3(dir, qvec) * inv_det;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = camera::dot3(e2, qvec) * inv_det;
    if t <= 1e-4 {
        return None;
    }
    let n = camera::norm3(camera::cross3(e1, e2));
    Some((t, n))
}

struct PickPart<'a> {
    verts: Cow<'a, [Vertex3d]>,
    indices: Cow<'a, [u32]>,
    local: M4,
    local_aabb: Option<Aabb>,
}

/// Raycasts pixel `(x, y)` inside a `<canvas3d>` of size `width x height` and returns the closest hit.
pub fn pick_scene_3d(
    scene: &Scene3dSpec,
    width: f32,
    height: f32,
    x: f32,
    y: f32,
) -> Option<PickHit3d> {
    if !width.is_finite() || !height.is_finite() || width < 1.0 || height < 1.0 {
        return None;
    }
    if !x.is_finite() || !y.is_finite() {
        return None;
    }

    struct PreparedMesh<'a> {
        mesh_index: usize,
        key: Option<String>,
        model: M4,
        instances: Vec<M4>,
        parts: Vec<PickPart<'a>>,
    }

    let mut prepared = Vec::with_capacity(scene.meshes.len());
    let mut fit_bounds: Vec<(Option<&str>, Aabb)> = Vec::new();
    let mut dummy_diags = Vec::new();
    let mut deform_scratch = Vec::new();
    let empty_pose = EvaluatedPose {
        node_worlds: Vec::new(),
        node_weights: Vec::new(),
        skin_matrices: Vec::new(),
    };

    for (mesh_index, m) in scene.meshes.iter().enumerate() {
        if m.wireframe {
            continue;
        }
        let model = world_matrix(&m.parents, m.position, m.rotation_deg, m.scale);
        if !camera::is_finite_m4(&model) {
            continue;
        }
        let mut parts: Vec<PickPart<'_>> = Vec::new();
        if let Some(uri) = m.model.as_deref() {
            let Some(cm) = load_cpu_model_cached(uri) else {
                continue;
            };
            let anim_active = !cm.animations.is_empty() && (m.animation.is_some() || m.animation_time.is_some());
            let anim_t = m.animation_time.unwrap_or_else(|| scene.time.unwrap_or(0.0));
            let pose = anim_active.then(|| {
                evaluate_cpu_pose(&cm, m.animation.as_deref(), anim_t, m.animation_speed, m.animation_loop)
            });
            for p in &cm.parts {
                let local = pose
                    .as_ref()
                    .and_then(|ep| ep.node_worlds.get(p.node_index).copied())
                    .unwrap_or(p.local);
                let use_deform = p.has_deformers() && (anim_active || !m.morph_weights.is_empty());
                if use_deform {
                    let mp = pose.as_ref().unwrap_or(&empty_pose);
                    deform_cpu_part_vertices(p, mp, &m.morph_weights, &mut deform_scratch);
                    let verts = deform_scratch.clone();
                    let local_aabb = Aabb::from_points(verts.iter().map(|v| v.position));
                    parts.push(PickPart {
                        verts: Cow::Owned(verts),
                        indices: Cow::Owned(p.indices.clone()),
                        local,
                        local_aabb,
                    });
                } else {
                    parts.push(PickPart {
                        verts: Cow::Owned(p.base_vertices.clone()),
                        indices: Cow::Owned(p.indices.clone()),
                        local,
                        local_aabb: p.local_aabb,
                    });
                }
            }
        } else {
            let geo: Option<Geometry> = match &m.geometry {
                Some(g) => build_custom(g, &mut dummy_diags),
                None => build_primitive(m, &mut dummy_diags),
            };
            let Some(geo) = geo else { continue };
            let local_aabb = Aabb::from_points(geo.vertices.iter().map(|v| v.position));
            parts.push(PickPart {
                verts: Cow::Owned(geo.vertices),
                indices: Cow::Owned(geo.indices),
                local: IDENTITY,
                local_aabb,
            });
        }

        let instances: Vec<M4> = if m.instances.is_empty() {
            vec![IDENTITY]
        } else {
            m.instances
                .iter()
                .map(|inst| mat4_trs(inst.position, inst.rotation_deg, inst.scale))
                .filter(camera::is_finite_m4)
                .collect()
        };
        if instances.is_empty() {
            continue;
        }

        for part in &parts {
            let Some(local_aabb) = part.local_aabb else { continue };
            let part_world = mat4_mul(&model, &part.local);
            if let Some(world_aabb) = instances
                .iter()
                .map(|im| local_aabb.transform(&mat4_mul(&part_world, im)))
                .reduce(Aabb::union)
            {
                fit_bounds.push((m.key.as_deref(), world_aabb));
            }
        }

        prepared.push(PreparedMesh {
            mesh_index,
            key: m.key.clone(),
            model,
            instances,
            parts,
        });
    }

    if prepared.is_empty() {
        return None;
    }

    let cam = resolve_camera(&scene.camera, width / height, &fit_bounds, &mut dummy_diags);
    if !camera::is_finite_m4(&cam.view_proj) {
        return None;
    }
    let inv_vp = mat4_inverse(&cam.view_proj);
    if !camera::is_finite_m4(&inv_vp) {
        return None;
    }

    let nx = (x / width) * 2.0 - 1.0;
    let ny = 1.0 - (y / height) * 2.0;
    let p_near = transform_point4(&inv_vp, [nx, ny, 0.0, 1.0]);
    let p_far = transform_point4(&inv_vp, [nx, ny, 1.0, 1.0]);
    if !p_near.iter().all(|v| v.is_finite()) || !p_far.iter().all(|v| v.is_finite()) {
        return None;
    }
    let ray_dir = camera::norm3(camera::sub3(p_far, p_near));
    if camera::dot3(ray_dir, ray_dir) < 0.25 {
        return None;
    }
    let ray_orig = p_near;

    let mut best_dist = f32::INFINITY;
    let mut best_hit: Option<PickHit3d> = None;

    for pm in &prepared {
        for part in &pm.parts {
            let part_world = mat4_mul(&pm.model, &part.local);
            for (inst_idx, inst_m) in pm.instances.iter().enumerate() {
                let world = mat4_mul(&part_world, inst_m);
                let inv_world = mat4_inverse(&world);
                let local_orig = transform_point(&inv_world, ray_orig);
                let local_dir = transform_vec3(&inv_world, ray_dir);
                if camera::dot3(local_dir, local_dir) < 1e-12 {
                    continue;
                }

                if let Some(local_aabb) = &part.local_aabb {
                    let world_aabb = local_aabb.transform(&world);
                    if !ray_aabb(ray_orig, ray_dir, &world_aabb, best_dist) {
                        continue;
                    }
                }

                let nmat = normal_matrix(&world);
                let has_instances = !scene.meshes[pm.mesh_index].instances.is_empty();
                for tri in part.indices.chunks_exact(3) {
                    let (Some(v0), Some(v1), Some(v2)) = (
                        part.verts.get(tri[0] as usize),
                        part.verts.get(tri[1] as usize),
                        part.verts.get(tri[2] as usize),
                    ) else {
                        continue;
                    };
                    let Some((_t_local, n_local)) =
                        ray_triangle(local_orig, local_dir, v0.position, v1.position, v2.position)
                    else {
                        continue;
                    };
                    let p_local = [
                        local_orig[0] + local_dir[0] * _t_local,
                        local_orig[1] + local_dir[1] * _t_local,
                        local_orig[2] + local_dir[2] * _t_local,
                    ];
                    let p_world = transform_point(&world, p_local);
                    let delta = camera::sub3(p_world, ray_orig);
                    let dist = camera::dot3(delta, delta).sqrt();
                    if dist < best_dist && camera::dot3(delta, ray_dir) > 0.0 {
                        best_dist = dist;
                        best_hit = Some(PickHit3d {
                            key: pm.key.clone(),
                            mesh_index: pm.mesh_index,
                            instance_index: has_instances.then_some(inst_idx),
                            distance: dist,
                            point: p_world,
                            normal: transform_normal(&nmat, n_local),
                        });
                    }
                }
            }
        }
    }

    best_hit
}

#[cfg(test)]
mod tests {
    use super::*;
    use lightitup_protocol::{CameraFit, CameraKind, Instance3dSpec, Mesh3dSpec};

    fn scene_two_boxes() -> Scene3dSpec {
        Scene3dSpec {
            camera: Camera3dSpec {
                position: [0.0, 0.0, 5.0],
                target: [0.0, 0.0, 0.0],
                fov_deg: 45.0,
                ..Default::default()
            },
            meshes: vec![
                Mesh3dSpec {
                    key: Some("front".into()),
                    primitive: "box".into(),
                    position: [0.0, 0.0, 1.0],
                    ..Default::default()
                },
                Mesh3dSpec {
                    key: Some("back".into()),
                    primitive: "box".into(),
                    position: [0.0, 0.0, -2.0],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }
    }

    #[test]
    fn picks_closest_mesh_and_misses_empty_space() {
        let s = scene_two_boxes();
        let hit = pick_scene_3d(&s, 200.0, 200.0, 100.0, 100.0).expect("center hit");
        assert_eq!(hit.key.as_deref(), Some("front"));
        assert_eq!(hit.mesh_index, 0);
        assert!(hit.normal[2] > 0.9, "{:?}", hit.normal);

        assert!(pick_scene_3d(&s, 200.0, 200.0, 5.0, 5.0).is_none());
    }

    #[test]
    fn picks_instanced_mesh_and_ortho_camera() {
        let mut s = Scene3dSpec {
            camera: Camera3dSpec {
                kind: CameraKind::Orthographic,
                position: [0.0, 0.0, 5.0],
                target: [0.0, 0.0, 0.0],
                ortho_height: 4.0,
                ..Default::default()
            },
            meshes: vec![Mesh3dSpec {
                key: Some("cubes".into()),
                primitive: "box".into(),
                instances: vec![
                    Instance3dSpec { position: [-2.0, 0.0, 0.0], ..Default::default() },
                    Instance3dSpec { position: [1.5, 0.0, 0.0], ..Default::default() },
                ],
                ..Default::default()
            }],
            ..Default::default()
        };
        let hit = pick_scene_3d(&s, 200.0, 200.0, 150.0, 100.0).expect("right instance hit");
        assert_eq!(hit.instance_index, Some(1));
        assert!(hit.point[0] >= 0.99, "{:?}", hit.point);

        s.camera.fit = Some(CameraFit::default());
        assert!(pick_scene_3d(&s, 200.0, 200.0, 150.0, 100.0).is_some());
    }

    #[test]
    fn orbit_state_clamps_pitch_and_zooms_smoothly() {
        let cam = Camera3dSpec { position: [0.0, 0.0, 4.0], target: [0.0; 3], ..Default::default() };
        let mut orbit = OrbitState::from_camera(&cam);
        orbit.drag(100.0, 5000.0);
        assert!(orbit.pitch <= 1.54);
        let d0 = orbit.distance;
        orbit.zoom(240);
        assert!(orbit.distance < d0);
        let mut out_cam = cam.clone();
        apply_orbit_to_camera(&mut out_cam, &orbit);
        assert!(out_cam.fit.is_none());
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

        fn vec3(lo: f32, hi: f32) -> impl Strategy<Value = [f32; 3]> {
            [lo..=hi, lo..=hi, lo..=hi]
        }

        proptest! {
            #![proptest_config(cfg())]

            #[test]
            fn ray_triangle_hits_centroid_and_misses_opposite(
                v0 in vec3(-10.0, 10.0),
                v1 in vec3(-10.0, 10.0),
                v2 in vec3(-10.0, 10.0),
                dist in 0.25f32..=25.0,
            ) {
                let area2 = camera::cross3(camera::sub3(v1, v0), camera::sub3(v2, v0));
                prop_assume!(camera::dot3(area2, area2) > 1e-2);
                let n = camera::norm3(area2);
                let centroid = [
                    (v0[0] + v1[0] + v2[0]) / 3.0,
                    (v0[1] + v1[1] + v2[1]) / 3.0,
                    (v0[2] + v1[2] + v2[2]) / 3.0,
                ];
                let orig = [centroid[0] + n[0] * dist, centroid[1] + n[1] * dist, centroid[2] + n[2] * dist];
                let toward = [-n[0], -n[1], -n[2]];
                let (t, hit_n) = ray_triangle(orig, toward, v0, v1, v2).expect("centroid hit");
                prop_assert!((t - dist).abs() < 2e-3, "t={t} dist={dist}");
                prop_assert!((camera::dot3(hit_n, hit_n).sqrt() - 1.0).abs() < 1e-4);
                prop_assert!(ray_triangle(orig, n, v0, v1, v2).is_none());
            }

            #[test]
            fn ray_aabb_never_falsely_culls_triangle_hit(
                v0 in vec3(-8.0, 8.0),
                v1 in vec3(-8.0, 8.0),
                v2 in vec3(-8.0, 8.0),
                u in 0.1f32..=0.8,
                v in 0.1f32..=0.8,
                orig in vec3(-15.0, 15.0),
            ) {
                prop_assume!(u + v < 0.95);
                let p = [
                    v0[0] + (v1[0] - v0[0]) * u + (v2[0] - v0[0]) * v,
                    v0[1] + (v1[1] - v0[1]) * u + (v2[1] - v0[1]) * v,
                    v0[2] + (v1[2] - v0[2]) * u + (v2[2] - v0[2]) * v,
                ];
                let delta = camera::sub3(p, orig);
                prop_assume!(camera::dot3(delta, delta) > 0.05);
                let dir = camera::norm3(delta);
                if let Some((t, _)) = ray_triangle(orig, dir, v0, v1, v2) {
                    let aabb = Aabb::from_points([v0, v1, v2]).unwrap();
                    prop_assert!(ray_aabb(orig, dir, &aabb, t + 1e-3), "aabb culled valid hit");
                }
            }

            #[test]
            fn orbit_round_trip_and_bounds(
                target in vec3(-20.0, 20.0),
                offset in vec3(-30.0, 30.0),
                dx in -500.0f32..=500.0,
                dy in -500.0f32..=500.0,
                wheel in -1200i32..=1200,
            ) {
                prop_assume!(camera::dot3(offset, offset) > 0.25);
                let cam = Camera3dSpec {
                    position: [target[0] + offset[0], target[1] + offset[1], target[2] + offset[2]],
                    target,
                    ..Default::default()
                };
                let mut orbit = OrbitState::from_camera(&cam);
                let p0 = orbit.position();
                for k in 0..3 {
                    prop_assert!((p0[k] - cam.position[k]).abs() < 1e-3);
                }
                orbit.drag(dx, dy);
                orbit.zoom(wheel);
                prop_assert!(orbit.pitch >= -1.54 && orbit.pitch <= 1.54);
                prop_assert!(orbit.distance >= 0.15 && orbit.distance <= 200.0);
                let rel = camera::sub3(orbit.position(), orbit.target);
                let d = camera::dot3(rel, rel).sqrt();
                prop_assert!((d - orbit.distance).abs() < 1e-3);
            }

            #[test]
            fn pick_scene_never_panics_and_returns_valid_hits(
                w in prop_oneof![Just(0.0f32), Just(f32::NAN), 1.0f32..=1000.0],
                h in prop_oneof![Just(0.0f32), Just(f32::NAN), 1.0f32..=1000.0],
                x in prop_oneof![Just(f32::NAN), Just(f32::INFINITY), -200.0f32..=1200.0],
                y in prop_oneof![Just(f32::NAN), Just(f32::NEG_INFINITY), -200.0f32..=1200.0],
                ortho in any::<bool>(),
            ) {
                let s = Scene3dSpec {
                    camera: Camera3dSpec {
                        kind: if ortho { CameraKind::Orthographic } else { CameraKind::Perspective },
                        ..Default::default()
                    },
                    meshes: vec![Mesh3dSpec { key: Some("b".into()), primitive: "box".into(), ..Default::default() }],
                    ..Default::default()
                };
                if let Some(hit) = pick_scene_3d(&s, w, h, x, y) {
                    prop_assert!(hit.distance.is_finite() && hit.distance > 0.0);
                    prop_assert!(hit.point.iter().all(|v| v.is_finite()));
                    let nlen = camera::dot3(hit.normal, hit.normal).sqrt();
                    prop_assert!((nlen - 1.0).abs() < 1e-3, "normal len {nlen}");
                }
            }
        }
    }
}

#[cfg(test)]
mod bend_conformance {
    use super::*;
    use lightitup_protocol::{Camera3dSpec, Instance3dSpec, Light3dSpec, Mesh3dSpec};

    fn tri_scene() -> Scene3dSpec {
        Scene3dSpec {
            camera: Camera3dSpec { position: [0.0, 0.0, 5.0], target: [0.0; 3], fov_deg: 45.0, ..Default::default() },
            meshes: vec![
                Mesh3dSpec { key: Some("front".into()), primitive: "box".into(), position: [0.0, 0.0, 1.0], ..Default::default() },
                Mesh3dSpec { key: Some("back".into()), primitive: "box".into(), position: [0.0, 0.0, -2.0], ..Default::default() },
            ],
            ..Default::default()
        }
    }

    #[test]
    fn ray_triangle_hits_forward_and_misses_reversed() {
        let (v0, v1, v2) = ([0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [0.0, 2.0, 0.0]);
        let centroid = [0.5, 0.5, 0.0];
        let orig = [0.5, 0.5, 5.0];
        let dir = [0.0, 0.0, -1.0];
        let (t, n) = ray_triangle(orig, dir, v0, v1, v2).expect("forward ray hits");
        assert!((t - 5.0).abs() < 1e-4, "t={t}");
        assert!(camera::dot3(n, n).is_finite());
        assert!(ray_triangle(orig, [0.0, 0.0, 1.0], v0, v1, v2).is_none(), "reversed ray must miss");
        assert!(ray_triangle(orig, dir, v0, v1, v2).is_some());
        // Degenerate (zero-area) and non-finite triangles never produce hits.
        assert!(ray_triangle(orig, dir, v0, v0, v0).is_none());
        assert!(ray_triangle(orig, dir, [f32::NAN; 3], v1, v2).is_none());
        assert!(ray_triangle([f32::NAN; 3], dir, v0, v1, v2).is_none());
        let _ = centroid;
    }

    #[test]
    fn ray_aabb_never_false_culls_valid_triangles() {
        let verts = [
            [0.0, 0.0, 0.0],
            [2.0, 0.0, 0.0],
            [0.0, 2.0, 0.0],
            [0.0, 0.0, 2.0],
            [1.0, 1.0, 1.0],
            [-1.5, 0.5, 1.0],
        ];
        for &v0 in &verts {
            for &v1 in &verts {
                for &v2 in &verts {
                    let area = camera::cross3(camera::sub3(v1, v0), camera::sub3(v2, v0));
                    if camera::dot3(area, area) < 1e-4 {
                        continue;
                    }
                    let t3 = 1.0 / 3.0;
                    let centroid = [
                        (v0[0] + v1[0] + v2[0]) * t3,
                        (v0[1] + v1[1] + v2[1]) * t3,
                        (v0[2] + v1[2] + v2[2]) * t3,
                    ];
                    let n = camera::norm3(area);
                    let orig = [centroid[0] + n[0] * 4.0, centroid[1] + n[1] * 4.0, centroid[2] + n[2] * 4.0];
                    let dir = camera::norm3(camera::sub3(centroid, orig));
                    if let Some((t, _)) = ray_triangle(orig, dir, v0, v1, v2) {
                        let aabb = Aabb::from_points([v0, v1, v2]).unwrap();
                        assert!(ray_aabb(orig, dir, &aabb, t + 1e-3), "AABB culled a valid hit at t={t}");
                    }
                }
            }
        }
    }

    #[test]
    fn orbit_state_survives_non_finite_inputs_and_clamps() {
        let bad = Camera3dSpec {
            position: [f32::NAN, f32::INFINITY, f32::NEG_INFINITY],
            target: [f32::NAN; 3],
            ..Default::default()
        };
        let mut o = OrbitState::from_camera(&bad);
        assert!(o.distance.is_finite() && o.yaw.is_finite() && o.pitch.is_finite(), "{o:?}");

        let before = o;
        o.drag(f32::NAN, 1.0);
        assert_eq!(o, before, "NaN drag is not a no-op");
        o.drag(1.0, f32::INFINITY);
        assert_eq!(o, before, "Inf drag is not a no-op");

        o.drag(0.0, 1e9);
        assert!(o.pitch >= -1.54 && o.pitch <= 1.54, "pitch {} left range", o.pitch);
        o.drag(0.0, -1e9);
        assert!(o.pitch >= -1.54 && o.pitch <= 1.54);

        let mut far = OrbitState { distance: 1e9, ..o };
        far.zoom(0);
        assert!(far.distance <= 200.0 && far.distance >= 0.15);
        let mut near = OrbitState { distance: 0.0, ..o };
        near.zoom(0);
        assert!(near.distance >= 0.15);
        let mut nan = OrbitState { distance: f32::NAN, yaw: f32::NAN, pitch: f32::NAN, target: [0.0; 3] };
        nan.drag(5.0, 5.0);
        nan.zoom(1200);
        assert!(nan.distance.is_finite() && nan.yaw.is_finite() && nan.pitch.is_finite(), "{nan:?}");
    }

    #[test]
    fn orbit_round_trips_camera_position() {
        let cases = [
            ([0.0, 0.0, 4.0], [0.0; 3]),
            ([3.0, -2.5, 1.5], [1.0, 0.5, -0.5]),
            ([-6.0, 7.0, -8.0], [2.0, -1.0, 3.0]),
        ];
        for (position, target) in cases {
            let cam = Camera3dSpec { position, target, ..Default::default() };
            let o = OrbitState::from_camera(&cam);
            let p = o.position();
            for k in 0..3 {
                assert!((p[k] - position[k]).abs() < 1e-2, "round-trip {p:?} vs {position:?}");
            }
        }
    }

    #[test]
    fn picks_closest_across_instances_and_skips_wireframe() {
        let s = tri_scene();
        let hit = pick_scene_3d(&s, 200.0, 200.0, 100.0, 100.0).expect("center hit");
        assert_eq!(hit.key.as_deref(), Some("front"));
        assert_eq!(hit.mesh_index, 0);
        assert!(hit.distance.is_finite() && hit.distance > 0.0);

        let inst = Scene3dSpec {
            camera: lightitup_protocol::Camera3dSpec {
                kind: lightitup_protocol::CameraKind::Orthographic,
                position: [0.0, 0.0, 5.0],
                target: [0.0; 3],
                ortho_height: 4.0,
                ..Default::default()
            },
            meshes: vec![Mesh3dSpec {
                key: Some("cubes".into()),
                primitive: "box".into(),
                instances: vec![
                    Instance3dSpec { position: [-2.0, 0.0, 0.0], ..Default::default() },
                    Instance3dSpec { position: [1.5, 0.0, 0.0], ..Default::default() },
                ],
                ..Default::default()
            }],
            ..Default::default()
        };
        let hit = pick_scene_3d(&inst, 200.0, 200.0, 150.0, 100.0).expect("right instance hit");
        assert_eq!(hit.instance_index, Some(1), "closest instance must win");
        assert!(hit.point[0] >= 0.99);

        let mut wire = tri_scene();
        for m in &mut wire.meshes {
            m.wireframe = true;
        }
        assert!(pick_scene_3d(&wire, 200.0, 200.0, 100.0, 100.0).is_none(), "wireframe meshes must be skipped");

        let mut nan_cam = tri_scene();
        nan_cam.camera.position = [f32::NAN; 3];
        if let Some(hit) = pick_scene_3d(&nan_cam, 200.0, 200.0, 100.0, 100.0) {
            assert!(hit.distance.is_finite() && hit.point.iter().all(|v| v.is_finite()));
        }
    }

    #[test]
    fn light_specs_do_not_disturb_picking() {
        let mut s = tri_scene();
        s.lights = vec![Light3dSpec { kind: lightitup_protocol::LightKind::Spot, angle_deg: f32::NAN, ..Default::default() }];
        assert!(pick_scene_3d(&s, 200.0, 200.0, 100.0, 100.0).is_some());
    }
}
