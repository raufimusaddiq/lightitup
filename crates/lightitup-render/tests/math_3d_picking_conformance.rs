//! Native conformance tests for 3D camera picking and orbit state, mirroring
//! the Bend laws in `specs/math_3d_camera_pick`.

use lightitup_protocol::{Camera3dSpec, CameraFit, CameraKind, Instance3dSpec, Mesh3dSpec, Scene3dSpec};
use lightitup_render::{OrbitState, apply_orbit_to_camera, pick_scene_3d};

fn scene_two_boxes() -> Scene3dSpec {
    Scene3dSpec {
        camera: Camera3dSpec { position: [0.0, 0.0, 5.0], target: [0.0; 3], fov_deg: 45.0, ..Default::default() },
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
fn pick_selects_the_closest_positive_hit() {
    let s = scene_two_boxes();
    let hit = pick_scene_3d(&s, 200.0, 200.0, 100.0, 100.0).expect("center hit");
    assert_eq!(hit.key.as_deref(), Some("front"), "closest box must win");
    assert_eq!(hit.mesh_index, 0);
    assert!(hit.distance > 0.0 && hit.distance.is_finite());
    assert!(hit.point.iter().all(|v| v.is_finite()));
}

#[test]
fn pick_misses_empty_space() {
    let s = scene_two_boxes();
    assert!(pick_scene_3d(&s, 200.0, 200.0, 5.0, 5.0).is_none());
}

#[test]
fn pick_skips_wireframe_meshes() {
    let mut s = scene_two_boxes();
    for m in &mut s.meshes {
        m.wireframe = true;
    }
    assert!(pick_scene_3d(&s, 200.0, 200.0, 100.0, 100.0).is_none());
}

#[test]
fn pick_prefers_nearer_instance() {
    let mut s = Scene3dSpec {
        camera: Camera3dSpec {
            kind: CameraKind::Orthographic,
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
    let hit = pick_scene_3d(&s, 200.0, 200.0, 150.0, 100.0).expect("right instance hit");
    assert_eq!(hit.instance_index, Some(1));
    assert!(hit.point[0] >= 0.99, "{:?}", hit.point);

    s.camera.fit = Some(CameraFit::default());
    assert!(pick_scene_3d(&s, 200.0, 200.0, 150.0, 100.0).is_some());
}

#[test]
fn pick_recovers_from_non_finite_inputs() {
    let mut s = scene_two_boxes();
    assert!(pick_scene_3d(&s, f32::NAN, 200.0, 100.0, 100.0).is_none());
    assert!(pick_scene_3d(&s, 200.0, 0.0, 100.0, 100.0).is_none());
    s.camera.position = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY];
    if let Some(hit) = pick_scene_3d(&s, 200.0, 200.0, 100.0, 100.0) {
        assert!(hit.distance.is_finite() && hit.point.iter().all(|v| v.is_finite()));
    }
    s.camera.position = [0.0, 0.0, 5.0];
    s.meshes[0].position = [f32::NAN; 3];
    assert!(pick_scene_3d(&s, 200.0, 200.0, 100.0, 100.0).is_some());
}

#[test]
fn orbit_pitch_and_distance_stay_bounded() {
    let cam = Camera3dSpec { position: [0.0, 0.0, 4.0], target: [0.0; 3], ..Default::default() };
    let mut o = OrbitState::from_camera(&cam);
    o.drag(0.0, 1e9);
    assert!(o.pitch >= -1.54 && o.pitch <= 1.54, "pitch {} out of range", o.pitch);
    o.drag(0.0, -1e9);
    assert!(o.pitch >= -1.54 && o.pitch <= 1.54);
    o.zoom(120_000);
    assert!(o.distance >= 0.15 && o.distance <= 200.0, "distance {} out of range", o.distance);
    o.zoom(-120_000);
    assert!(o.distance >= 0.15 && o.distance <= 200.0);
}

#[test]
fn non_finite_drag_and_zoom_are_safe_no_ops() {
    let cam = Camera3dSpec { position: [1.0, 2.0, 3.0], target: [0.0; 3], ..Default::default() };
    let mut o = OrbitState::from_camera(&cam);
    let before = o;
    o.drag(f32::NAN, 1.0);
    o.drag(1.0, f32::INFINITY);
    o.drag(f32::NEG_INFINITY, f32::NAN);
    assert_eq!(o, before);

    let mut corrupted = OrbitState { target: [0.0; 3], yaw: f32::NAN, pitch: f32::NAN, distance: f32::NAN };
    corrupted.drag(3.0, 4.0);
    assert!(corrupted.yaw.is_finite() && corrupted.pitch.is_finite());
    corrupted.zoom(240);
    assert!(corrupted.distance.is_finite());
    assert!(corrupted.distance >= 0.15 && corrupted.distance <= 200.0);
}

#[test]
fn orbit_spherical_round_trip_preserves_camera_position() {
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
fn apply_orbit_writes_position_and_clears_fit() {
    let mut cam = Camera3dSpec { position: [0.0, 0.0, 4.0], target: [1.0, 2.0, 3.0], fit: Some(CameraFit::default()), ..Default::default() };
    let o = OrbitState::from_camera(&cam);
    apply_orbit_to_camera(&mut cam, &o);
    assert!(cam.fit.is_none());
    for k in 0..3 {
        assert!((cam.position[k] - o.position()[k]).abs() < 1e-5);
    }
    assert_eq!(cam.target, o.target);
}
