//! Factual, actionable checks on a rendered 3D frame and its scene (never style advice).

use lightitup_protocol::{Diagnostic, Scene3dSpec};

use super::camera::{Aabb, ResolvedCamera};

pub(crate) struct DiagItem {
    pub source: String,
    pub aabb: Aabb,
    /// Planes/rings: a camera "inside" their AABB is normal.
    pub flat: bool,
}

pub(crate) fn frame_diagnostics(bgra: &[u8], scene: &Scene3dSpec, cam: &ResolvedCamera, items: &[DiagItem]) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    // Coverage-weighted pixel checks on un-premultiplied color.
    let mut covered = 0usize;
    let mut dark = 0usize;
    let mut blown = 0usize;
    for p in bgra.chunks_exact(4) {
        let a = p[3] as u32;
        if a < 128 {
            continue;
        }
        covered += 1;
        let ch = [p[0], p[1], p[2]].map(|c| (c as u32 * 255 / a).min(255));
        if ch.iter().all(|&c| c < 8) {
            dark += 1;
        }
        if ch.iter().all(|&c| c >= 250) {
            blown += 1;
        }
    }
    let lit_by_something = scene.lights.iter().any(|l| l.intensity > 0.0)
        || scene.environment.is_some()
        || scene.ambient_intensity > 0.0
        || scene.meshes.iter().any(|m| m.emissive.is_some() && m.emissive_intensity > 0.0 || m.wgsl.is_some() || m.model.is_some());
    if !scene.meshes.is_empty() && !lit_by_something {
        out.push(
            Diagnostic::warning("no_light", "nothing lights the scene: no lights, environment, ambient or emissive")
                .with_hint("add ctx.light(\"directional\", { position: [3, 5, 4], intensity: 3 }) or ctx.environment({...})"),
        );
    }
    if covered > 0 && dark * 100 >= covered * 99 {
        out.push(
            Diagnostic::warning("frame_black", "the rendered meshes are black")
                .with_hint("add or brighten lights/environment/ambient, raise `exposure`, or check light direction (position → target)"),
        );
    }
    if covered > 0 && blown * 100 >= covered * 40 {
        out.push(
            Diagnostic::warning("frame_blown_out", format!("{}% of the meshes render pure white", blown * 100 / covered))
                .with_hint("if unintended: lower light intensity or `exposure`, or use toneMapping \"neutral\"/\"agx\"; ignore for deliberately white/emissive subjects"),
        );
    }
    let m = &cam.view_proj;
    let mut seen = std::collections::HashSet::new();
    for it in items {
        let (a, b) = (it.aabb.min, it.aabb.max);
        let clips: Vec<[f32; 4]> = (0..8)
            .map(|i| {
                let p = [if i & 1 == 0 { a[0] } else { b[0] }, if i & 2 == 0 { a[1] } else { b[1] }, if i & 4 == 0 { a[2] } else { b[2] }];
                [0, 1, 2, 3].map(|r| m[0][r] * p[0] + m[1][r] * p[1] + m[2][r] * p[2] + m[3][r])
            })
            .collect();
        let outside = clips.iter().all(|c| c[0] < -c[3])
            || clips.iter().all(|c| c[0] > c[3])
            || clips.iter().all(|c| c[1] < -c[3])
            || clips.iter().all(|c| c[1] > c[3])
            || clips.iter().all(|c| c[2] < 0.0)
            || clips.iter().all(|c| c[2] > c[3]);
        if outside && seen.insert((&it.source, "out")) {
            out.push(
                Diagnostic::warning("mesh_outside_view", "this mesh is entirely outside the camera view")
                    .with_hint("move it in front of the camera, aim camera.target at it, or use camera.fit")
                    .with_source(it.source.clone()),
            );
        }
        let e = [(b[0] - a[0]) * 0.1, (b[1] - a[1]) * 0.1, (b[2] - a[2]) * 0.1];
        let c = cam.position;
        let inside = (0..3).all(|k| c[k] > a[k] + e[k] && c[k] < b[k] - e[k]);
        if inside && !it.flat && seen.insert((&it.source, "in")) {
            out.push(
                Diagnostic::warning("camera_inside_mesh", "the camera is inside this mesh, so its back faces are culled away")
                    .with_hint("move the camera outside it, or set side: \"back\"/\"double\" if that is intended (e.g. a room)")
                    .with_source(it.source.clone()),
            );
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::tests::{gpu, px};
    use lightitup_protocol::{Camera3dSpec, CameraFit, CameraKind, Light3dSpec, Mesh3dSpec, Scene3dSpec};

    fn lit(meshes: Vec<Mesh3dSpec>, camera: Camera3dSpec) -> Scene3dSpec {
        Scene3dSpec { camera, ambient_intensity: 1.0, lights: vec![Light3dSpec { intensity: 2.0, ..Default::default() }], meshes, ..Default::default() }
    }

    fn covered_rows(bgra: &[u8], w: u32, h: u32) -> usize {
        (0..h).filter(|&y| (0..w).any(|x| px(bgra, w, x, y)[3] > 128)).count()
    }

    fn codes(d: &[lightitup_protocol::Diagnostic]) -> Vec<&str> {
        d.iter().map(|d| d.code.as_str()).collect()
    }

    #[test]
    fn fit_frames_mesh_far_away() {
        let Some(mut r) = gpu() else { return };
        let cam = Camera3dSpec { fit: Some(CameraFit::default()), ..Default::default() };
        let s = lit(vec![Mesh3dSpec { primitive: "sphere".into(), position: [50.0, 0.0, 0.0], ..Default::default() }], cam);
        let out = r.render_scene(&s, 64, 64).unwrap();
        assert!(!codes(&out.diagnostics).contains(&"mesh_outside_view"), "{:?}", out.diagnostics);
        let rows = covered_rows(&out.bgra, 64, 64) as f32 / 64.0;
        assert!((0.3..=0.9).contains(&rows), "sphere covers {rows} of the frame height");
    }

    #[test]
    fn fit_unknown_target_warns() {
        let Some(mut r) = gpu() else { return };
        let cam = Camera3dSpec { fit: Some(CameraFit { targets: vec!["nope".into()], padding: 0.1 }), ..Default::default() };
        let out = r.render_scene(&lit(vec![Mesh3dSpec::default()], cam), 16, 16).unwrap();
        assert!(codes(&out.diagnostics).contains(&"unknown_fit_target"));
    }

    #[test]
    fn ortho_height_controls_scale() {
        let Some(mut r) = gpu() else { return };
        let rows = |r: &mut crate::wgpu_3d::Wgpu3dRenderer, hgt: f32| {
            let cam = Camera3dSpec { kind: CameraKind::Orthographic, ortho_height: hgt, ..Default::default() };
            let out = r.render_scene(&lit(vec![Mesh3dSpec::default()], cam), 64, 64).unwrap();
            covered_rows(&out.bgra, 64, 64) as f32 / 64.0
        };
        let (a, b) = (rows(&mut r, 2.0), rows(&mut r, 4.0));
        assert!((a - 0.5).abs() < 0.05 && (b - 0.25).abs() < 0.05, "ortho 2 → {a}, ortho 4 → {b}");
    }

    #[test]
    fn black_frame_rule() {
        let Some(mut r) = gpu() else { return };
        let s = Scene3dSpec { meshes: vec![Mesh3dSpec::default()], ..Default::default() };
        let out = r.render_scene(&s, 32, 32).unwrap();
        let c = codes(&out.diagnostics);
        assert!(c.contains(&"frame_black") && c.contains(&"no_light"), "{c:?}");
        let ok = r.render_scene(&lit(vec![Mesh3dSpec::default()], Camera3dSpec::default()), 32, 32).unwrap();
        assert!(!codes(&ok.diagnostics).contains(&"frame_black"));
    }

    #[test]
    fn no_light_silenced_by_emissive() {
        let Some(mut r) = gpu() else { return };
        let s = Scene3dSpec { meshes: vec![Mesh3dSpec { emissive: Some("#ff0000".into()), ..Default::default() }], ..Default::default() };
        let out = r.render_scene(&s, 32, 32).unwrap();
        assert!(!codes(&out.diagnostics).contains(&"no_light"), "{:?}", out.diagnostics);
    }

    #[test]
    fn blown_out_rule() {
        let Some(mut r) = gpu() else { return };
        let mut s = lit(vec![Mesh3dSpec { primitive: "plane".into(), width: Some(8.0), height: Some(8.0), ..Default::default() }], Camera3dSpec::default());
        s.lights[0].intensity = 500.0;
        s.tone_mapping = lightitup_protocol::ToneMapping::None;
        let out = r.render_scene(&s, 32, 32).unwrap();
        assert!(codes(&out.diagnostics).contains(&"frame_blown_out"), "{:?}", out.diagnostics);
    }

    #[test]
    fn outside_view_names_mesh_key() {
        let Some(mut r) = gpu() else { return };
        let m = Mesh3dSpec { key: Some("lost".into()), position: [0.0, 0.0, 50.0], ..Default::default() };
        let out = r.render_scene(&lit(vec![Mesh3dSpec::default(), m], Camera3dSpec::default()), 16, 16).unwrap();
        let d = out.diagnostics.iter().find(|d| d.code == "mesh_outside_view").expect("diagnostic");
        assert_eq!(d.source.as_deref(), Some("mesh:lost"));
    }

    #[test]
    fn camera_inside_box_warns() {
        let Some(mut r) = gpu() else { return };
        let room = Mesh3dSpec { key: Some("room".into()), scale: [20.0; 3], ..Default::default() };
        let out = r.render_scene(&lit(vec![room], Camera3dSpec::default()), 16, 16).unwrap();
        let d = out.diagnostics.iter().find(|d| d.code == "camera_inside_mesh").expect("diagnostic");
        assert_eq!(d.source.as_deref(), Some("mesh:room"));
    }
}
