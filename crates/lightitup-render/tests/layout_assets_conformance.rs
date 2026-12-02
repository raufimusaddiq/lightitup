//! Native Windows conformance tests for the T-8 Bend model in
//! `specs/layout_assets`: typography inheritance/non-leakage, CSS quad
//! expansion, hit-region invariants, asset URI confinement, and WCAG
//! luminance. Private helpers (`parse_css_quad`, `wcag_luminance`) are
//! covered by unit tests inside their modules.

use std::path::{Path, PathBuf};

use lightitup_protocol::{
    Environment3dSpec, FontWeightSpec, Mesh3dSpec, NodeKind, ScalarOrPx, Scene3dSpec, SpacingSpec,
    StyleProps, WidgetNode,
};
use lightitup_render::{
    TextMeasurer, compute_layout, resolve_asset_uri, resolve_widget_assets,
};

struct StubMeasurer;

impl TextMeasurer for StubMeasurer {
    fn measure_text(&self, text: &str, style: &StyleProps, max_width: Option<f32>) -> (f32, f32) {
        let fs = style.font_size.unwrap_or(14.0);
        let w = text.len() as f32 * fs * 0.55;
        let w = max_width.map_or(w, |m| w.min(m));
        (w, fs * 1.25)
    }
}

fn layout(root: &WidgetNode, w: f32, h: f32) -> lightitup_render::ComputedLayout {
    compute_layout(root, w, h, &StubMeasurer).expect("layout")
}

// ===========================================================================
// Typography inheritance and non-leakage
// ===========================================================================

#[test]
fn typography_inherits_only_when_child_field_is_none() {
    let root = WidgetNode {
        kind: NodeKind::Box,
        key: Some("root".into()),
        style: StyleProps {
            width: Some(ScalarOrPx::Px(200.0)),
            height: Some(ScalarOrPx::Px(100.0)),
            color: Some("#7cf3ff".into()),
            font_family: Some("Inter".into()),
            font_size: Some(42.0),
            font_weight: Some(FontWeightSpec::Numeric(700)),
            letter_spacing: Some(1.5),
            line_height: Some(1.25),
            text_align: Some("center".into()),
            max_lines: Some(3),
            font_variant: Some("small-caps".into()),
            text_shadow: Some("0 2px 4px rgba(0,0,0,0.8)".into()),
            background: Some("#ff0000".into()),
            padding: Some(SpacingSpec::Uniform(16.0)),
            border_radius: Some(12.0),
            ..Default::default()
        },
        children: vec![WidgetNode {
            kind: NodeKind::Text,
            key: Some("label".into()),
            text: Some("Hi".into()),
            style: StyleProps::default(),
            ..Default::default()
        }],
        ..Default::default()
    };

    let computed = layout(&root, 200.0, 100.0);
    let child = computed
        .nodes
        .iter()
        .find(|n| n.node.key.as_deref() == Some("label"))
        .expect("child");

    assert_eq!(child.style.color.as_deref(), Some("#7cf3ff"));
    assert_eq!(child.style.font_family.as_deref(), Some("Inter"));
    assert_eq!(child.style.font_size, Some(42.0));
    assert_eq!(
        child.style.font_weight,
        Some(FontWeightSpec::Numeric(700))
    );
    assert_eq!(child.style.letter_spacing, Some(1.5));
    assert_eq!(child.style.line_height, Some(1.25));
    assert_eq!(child.style.text_align.as_deref(), Some("center"));
    assert_eq!(child.style.max_lines, Some(3));
    assert_eq!(child.style.font_variant.as_deref(), Some("small-caps"));
    assert_eq!(
        child.style.text_shadow.as_deref(),
        Some("0 2px 4px rgba(0,0,0,0.8)")
    );

    // Non-inherited box properties never leak.
    assert_eq!(child.style.background, None);
    assert_eq!(child.style.padding, None);
    assert_eq!(child.style.border_radius, None);
}

#[test]
fn typography_child_some_always_overrides_parent() {
    let root = WidgetNode {
        kind: NodeKind::Box,
        style: StyleProps {
            width: Some(ScalarOrPx::Px(200.0)),
            height: Some(ScalarOrPx::Px(100.0)),
            color: Some("#111111".into()),
            font_family: Some("Inter".into()),
            font_size: Some(42.0),
            max_lines: Some(9),
            ..Default::default()
        },
        children: vec![WidgetNode {
            kind: NodeKind::Text,
            key: Some("label".into()),
            text: Some("Hi".into()),
            style: StyleProps {
                color: Some("#00ff00".into()),
                font_family: Some("Arial".into()),
                font_size: Some(12.0),
                max_lines: Some(1),
                ..Default::default()
            },
            ..Default::default()
        }],
        ..Default::default()
    };

    let computed = layout(&root, 200.0, 100.0);
    let child = &computed.nodes[1];
    assert_eq!(child.style.color.as_deref(), Some("#00ff00"));
    assert_eq!(child.style.font_family.as_deref(), Some("Arial"));
    assert_eq!(child.style.font_size, Some(12.0));
    assert_eq!(child.style.max_lines, Some(1));
}

// ===========================================================================
// CSS quad expansion through layout padding
// ===========================================================================

fn padded_child_origin(padding: &str) -> (f32, f32) {
    let root = WidgetNode {
        kind: NodeKind::Box,
        style: StyleProps {
            width: Some(ScalarOrPx::Px(100.0)),
            height: Some(ScalarOrPx::Px(100.0)),
            padding: Some(SpacingSpec::Text(padding.into())),
            ..Default::default()
        },
        children: vec![WidgetNode {
            kind: NodeKind::Box,
            key: Some("child".into()),
            style: StyleProps {
                width: Some(ScalarOrPx::Px(10.0)),
                height: Some(ScalarOrPx::Px(10.0)),
                ..Default::default()
            },
            ..Default::default()
        }],
        ..Default::default()
    };
    let computed = layout(&root, 100.0, 100.0);
    let child = computed
        .nodes
        .iter()
        .find(|n| n.node.key.as_deref() == Some("child"))
        .expect("child");
    (child.x, child.y)
}

#[test]
fn css_quad_expands_one_to_four_values() {
    assert_eq!(padded_child_origin("3px"), (3.0, 3.0));
    assert_eq!(padded_child_origin("1px 2px"), (2.0, 1.0));
    assert_eq!(padded_child_origin("1px 2px 3px"), (2.0, 1.0));
    assert_eq!(padded_child_origin("1px 2px 3px 4px"), (4.0, 1.0));
    // Re-expanding a 4-tuple is idempotent.
    assert_eq!(padded_child_origin("1px 2px 3px 4px"), (4.0, 1.0));
}

#[test]
fn css_quad_non_finite_values_reject_the_whole_quad() {
    for bad in ["NaN", "inf", "-inf", "1px NaN", "1px 2px inf", "1 px"] {
        assert_eq!(padded_child_origin(bad), (0.0, 0.0), "{bad}");
    }
}

// ===========================================================================
// Hit regions and layout report invariants
// ===========================================================================

#[test]
fn hit_regions_are_positive_transparent_excluded_and_preorder() {
    let root = WidgetNode {
        kind: NodeKind::Box,
        key: Some("root".into()),
        style: StyleProps {
            width: Some(ScalarOrPx::Px(200.0)),
            height: Some(ScalarOrPx::Px(120.0)),
            background: Some("#101010".into()),
            ..Default::default()
        },
        children: vec![
            WidgetNode {
                kind: NodeKind::Box,
                key: Some("first".into()),
                style: StyleProps {
                    width: Some(ScalarOrPx::Px(40.0)),
                    height: Some(ScalarOrPx::Px(20.0)),
                    background: Some("#222222".into()),
                    ..Default::default()
                },
                ..Default::default()
            },
            WidgetNode {
                kind: NodeKind::Box,
                key: Some("ghost".into()),
                style: StyleProps {
                    width: Some(ScalarOrPx::Px(30.0)),
                    height: Some(ScalarOrPx::Px(30.0)),
                    background: Some("#ffffff".into()),
                    opacity: Some(0.01),
                    ..Default::default()
                },
                ..Default::default()
            },
            WidgetNode {
                kind: NodeKind::Slider,
                key: Some("hot".into()),
                width: Some(50.0),
                height: Some(24.0),
                style: StyleProps {
                    opacity: Some(0.0),
                    ..Default::default()
                },
                ..Default::default()
            },
            WidgetNode {
                kind: NodeKind::Box,
                key: Some("second".into()),
                style: StyleProps {
                    width: Some(ScalarOrPx::Px(20.0)),
                    height: Some(ScalarOrPx::Px(20.0)),
                    background: Some("#333333".into()),
                    ..Default::default()
                },
                ..Default::default()
            },
        ],
        ..Default::default()
    };

    let computed = layout(&root, 240.0, 160.0);
    let regions = computed.extract_hit_regions();
    for r in &regions {
        assert!(r.width > 0.0 && r.height > 0.0, "{:?} not positive", r.key);
    }

    let keys: Vec<Option<String>> = regions.iter().map(|r| r.key.clone()).collect();
    assert!(keys.contains(&Some("root".into())));
    assert!(keys.contains(&Some("first".into())));
    assert!(keys.contains(&Some("second".into())));
    assert!(keys.contains(&Some("hot".into())), "interactive kept");
    assert!(!keys.contains(&Some("ghost".into())), "transparent dropped");

    // Pre-order DFS: root first, then children in declaration order.
    let pos = |k: &str| keys.iter().position(|x| x.as_deref() == Some(k)).unwrap();
    assert!(pos("root") < pos("first"));
    assert!(pos("first") < pos("hot"));
    assert!(pos("hot") < pos("second"));
}

#[test]
fn display_none_is_never_flagged_clipped_or_zero_sized() {
    let root = WidgetNode {
        kind: NodeKind::Box,
        style: StyleProps {
            width: Some(ScalarOrPx::Px(100.0)),
            height: Some(ScalarOrPx::Px(100.0)),
            ..Default::default()
        },
        children: vec![WidgetNode {
            kind: NodeKind::Box,
            key: Some("hidden".into()),
            style: StyleProps {
                display: Some("none".into()),
                width: Some(ScalarOrPx::Px(500.0)),
                height: Some(ScalarOrPx::Px(500.0)),
                ..Default::default()
            },
            ..Default::default()
        }],
        ..Default::default()
    };
    let computed = layout(&root, 100.0, 100.0);
    let report = computed
        .report
        .nodes
        .iter()
        .find(|n| n.key.as_deref() == Some("hidden"))
        .expect("hidden report");
    assert!(!report.clipped);
    assert!(!report.zero_sized);
}

// ===========================================================================
// Asset URI confinement
// ===========================================================================

struct TmpBundle(PathBuf);
impl Drop for TmpBundle {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn tmp_bundle(tag: &str) -> TmpBundle {
    let dir = std::env::temp_dir().join(format!(
        "liup-t8-assets-{tag}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("assets")).unwrap();
    std::fs::write(dir.join("assets").join("tex.png"), b"png").unwrap();
    std::fs::write(dir.join("secret.txt"), b"s").unwrap();
    TmpBundle(dir)
}

fn canvas3d_with_map(map: &str) -> WidgetNode {
    WidgetNode {
        kind: NodeKind::Canvas3d,
        scene3d: Some(Scene3dSpec {
            meshes: vec![Mesh3dSpec {
                map: Some(map.into()),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    }
}

#[test]
fn resolve_asset_uri_rejects_outside_assets() {
    let base = PathBuf::from(r"C:\Widgets\demo");
    assert!(resolve_asset_uri("asset://icons/logo.png", Some(&base)).is_ok());
    assert!(resolve_asset_uri("asset:///icons/logo.png", Some(&base)).is_ok());
    assert_eq!(
        resolve_asset_uri("data:image/png;base64,AAAA", None).unwrap(),
        "data:image/png;base64,AAAA"
    );

    for bad in [
        "asset://",
        "asset:///",
        "asset:////",
        "asset://.",
        "asset://./",
        "asset:///./",
        "asset://../secret",
        "asset://../../etc/passwd",
        "asset://./../../secret",
        r"asset://\\server\share\a.png",
        "asset:////server/share/a.png",
        r"C:\Windows\win.ini",
        r"\\server\share\a.png",
        "http://x/a.png",
        "file:///c:/a.png",
    ] {
        assert!(
            resolve_asset_uri(bad, Some(&base)).is_err(),
            "expected rejection: {bad}"
        );
    }
    assert!(resolve_asset_uri("asset://tex.png", None).is_err());
}

#[test]
fn rejected_3d_asset_slots_are_wiped_with_diagnostic() {
    let b = tmp_bundle("wiped");
    for bad in [
        "asset://../secret.txt",
        "asset://../../x.png",
        "asset:///",
        r"\\server\share\a.png",
        "http://x/a.png",
        "file:///c:/a.png",
        r"C:\Windows\win.ini",
    ] {
        let mut node = canvas3d_with_map(bad);
        let diags = resolve_widget_assets(&mut node, Some(&b.0));
        assert_eq!(
            node.scene3d.as_ref().unwrap().meshes[0].map,
            None,
            "{bad}"
        );
        assert!(
            diags
                .iter()
                .any(|d| d.code == "asset_path_rejected" && d.source.as_deref() == Some("mesh:0.map")),
            "{bad}: {diags:?}"
        );
    }

    // Missing base directory is rejected for every asset URI.
    let mut node = canvas3d_with_map("asset://tex.png");
    let diags = resolve_widget_assets(&mut node, None);
    assert_eq!(node.scene3d.as_ref().unwrap().meshes[0].map, None);
    assert_eq!(diags[0].code, "asset_path_rejected");
}

#[test]
fn data_uri_passes_and_bundle_asset_resolves() {
    let b = tmp_bundle("ok");
    let mut node = canvas3d_with_map("asset://tex.png");
    let diags = resolve_widget_assets(&mut node, Some(&b.0));
    assert!(diags.is_empty(), "{diags:?}");
    let resolved = node.scene3d.as_ref().unwrap().meshes[0]
        .map
        .clone()
        .expect("resolved");
    assert!(Path::new(&resolved).is_absolute());
    assert!(resolved.ends_with("tex.png"));
    assert!(std::fs::metadata(&resolved).is_ok());

    let mut node = canvas3d_with_map("data:image/png;base64,AAAA");
    node.scene3d.as_mut().unwrap().environment = Some(Environment3dSpec {
        map: Some("http://x/a.hdr".into()),
        ..Default::default()
    });
    let diags = resolve_widget_assets(&mut node, Some(&b.0));
    let scene = node.scene3d.as_ref().unwrap();
    assert_eq!(
        scene.meshes[0].map.as_deref(),
        Some("data:image/png;base64,AAAA")
    );
    assert_eq!(scene.environment.as_ref().unwrap().map, None);
    assert_eq!(diags[0].source.as_deref(), Some("environment.map"));
}
