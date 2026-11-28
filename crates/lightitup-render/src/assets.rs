//! Shared, confined asset resolution for widget trees (daemon, MCP preview, CLI preview, showcase).
//!
//! 3D asset props come from agent-written JS, so they are a trust boundary: only `asset://`
//! (under `<bundle>/assets/`) and `data:` URIs are accepted; everything else is rejected unread.

use std::path::{Path, PathBuf};

use lightitup_protocol::{Diagnostic, WidgetNode};

use crate::d2d_headless::resolve_asset_uri;

/// Resolves `node.image` (existing `<img>` semantics) and every 3D asset prop in the tree,
/// draining JS-recorded scene diagnostics. Rejected or missing 3D assets become `None`.
pub fn resolve_widget_assets(node: &mut WidgetNode, base_dir: Option<&Path>) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    walk(node, base_dir, &mut out);
    out
}

fn walk(node: &mut WidgetNode, base: Option<&Path>, out: &mut Vec<Diagnostic>) {
    if let (Some(src), Some(b)) = (node.image.as_deref(), base)
        && src.starts_with("asset://")
        && let Ok(resolved) = resolve_asset_uri(src, Some(b))
    {
        node.image = Some(resolved);
    }
    if let Some(scene) = node.scene3d.as_mut() {
        out.append(&mut scene.diagnostics);
        for (i, m) in scene.meshes.iter_mut().enumerate() {
            let who = m.key.clone().unwrap_or_else(|| i.to_string());
            for (field, slot) in [
                ("map", &mut m.map),
                ("normalMap", &mut m.normal_map),
                ("roughnessMap", &mut m.roughness_map),
                ("metalnessMap", &mut m.metalness_map),
                ("emissiveMap", &mut m.emissive_map),
                ("aoMap", &mut m.ao_map),
                ("model", &mut m.model),
            ] {
                check(slot, base, &format!("mesh:{who}.{field}"), out);
            }
        }
        if let Some(env) = scene.environment.as_mut() {
            check(&mut env.map, base, "environment.map", out);
        }
    }
    for c in &mut node.children {
        walk(c, base, out);
    }
}

fn check(slot: &mut Option<String>, base: Option<&Path>, source: &str, out: &mut Vec<Diagnostic>) {
    let Some(raw) = slot.take() else { return };
    let uri = raw.trim();
    if uri.starts_with("data:") {
        *slot = Some(raw);
        return;
    }
    let reject = |why: String| {
        Diagnostic::error("asset_path_rejected", why)
            .with_hint("reference files as asset://<path under the widget's assets/ folder> or embed a data: URI")
            .with_source(source)
    };
    if !uri.starts_with("asset://") {
        out.push(reject(format!("`{uri}` is not an asset:// or data: URI")));
        return;
    }
    let Some(base) = base else {
        out.push(reject(format!("`{uri}` needs a widget bundle directory; inline drafts can only use data: URIs")));
        return;
    };
    let path = match resolve_asset_uri(uri, Some(base)) {
        Ok(p) => PathBuf::from(p),
        Err(e) => return out.push(reject(e)),
    };
    let (Ok(file), Ok(root)) = (path.canonicalize(), base.join("assets").canonicalize()) else {
        out.push(
            Diagnostic::error("asset_not_found", format!("`{uri}` does not exist ({})", path.display()))
                .with_hint("put the file under the widget's assets/ folder")
                .with_source(source),
        );
        return;
    };
    // Canonical prefix check also catches symlink/junction escapes.
    if !file.starts_with(&root) || !file.is_file() {
        out.push(reject(format!("`{uri}` resolves outside the widget's assets/ folder")));
        return;
    }
    *slot = Some(strip_verbatim(&file));
}

/// `\\?\C:\x` → `C:\x` so downstream WIC / relative-path joins see an ordinary path.
fn strip_verbatim(p: &Path) -> String {
    let s = p.to_string_lossy();
    match s.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC\\") => rest.to_string(),
        _ => s.into_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lightitup_protocol::{Environment3dSpec, Mesh3dSpec, NodeKind, Scene3dSpec};
    use std::path::PathBuf;

    struct TmpBundle(PathBuf);
    impl Drop for TmpBundle {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn tmp_bundle(tag: &str) -> TmpBundle {
        let dir = std::env::temp_dir().join(format!("liup-assets-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("assets")).unwrap();
        std::fs::write(dir.join("assets").join("tex.png"), b"png").unwrap();
        std::fs::write(dir.join("secret.txt"), b"s").unwrap();
        TmpBundle(dir)
    }
    fn canvas3d_node_with_map(map: &str) -> WidgetNode {
        WidgetNode {
            kind: NodeKind::Canvas3d,
            scene3d: Some(Scene3dSpec {
                meshes: vec![Mesh3dSpec { map: Some(map.into()), ..Default::default() }],
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    #[test]
    fn rejects_hostile_3d_asset_strings_without_reading() {
        let b = tmp_bundle("hostile");
        for bad in [
            r"C:\Windows\win.ini",
            "asset://../secret.txt",
            "asset://../../x.png",
            r"\\server\share\a.png",
            "http://x/a.png",
            "file:///c:/a.png",
        ] {
            let mut node = canvas3d_node_with_map(bad);
            let d = resolve_widget_assets(&mut node, Some(&b.0));
            assert_eq!(node.scene3d.as_ref().unwrap().meshes[0].map, None, "{bad}");
            assert_eq!(d[0].code, "asset_path_rejected", "{bad}");
            assert_eq!(d[0].source.as_deref(), Some("mesh:0.map"));
        }
    }

    #[test]
    fn resolves_bundle_asset_and_reports_missing() {
        let b = tmp_bundle("resolve");
        let mut node = canvas3d_node_with_map("asset://tex.png");
        let d = resolve_widget_assets(&mut node, Some(&b.0));
        assert!(d.is_empty(), "{d:?}");
        let resolved = node.scene3d.as_ref().unwrap().meshes[0].map.clone().unwrap();
        assert!(Path::new(&resolved).is_absolute() && resolved.ends_with("tex.png"), "{resolved}");
        assert!(std::fs::metadata(&resolved).is_ok());

        let mut node = canvas3d_node_with_map("asset://nope.png");
        let d = resolve_widget_assets(&mut node, Some(&b.0));
        assert_eq!(node.scene3d.as_ref().unwrap().meshes[0].map, None);
        assert_eq!(d[0].code, "asset_not_found");
    }

    #[test]
    fn data_uri_passes_and_env_map_is_resolved() {
        let b = tmp_bundle("data");
        let mut node = canvas3d_node_with_map("data:image/png;base64,AAAA");
        node.scene3d.as_mut().unwrap().environment =
            Some(Environment3dSpec { map: Some("asset://missing.hdr".into()), ..Default::default() });
        let d = resolve_widget_assets(&mut node, Some(&b.0));
        let s = node.scene3d.as_ref().unwrap();
        assert_eq!(s.meshes[0].map.as_deref(), Some("data:image/png;base64,AAAA"));
        assert_eq!(s.environment.as_ref().unwrap().map, None);
        assert_eq!(d[0].source.as_deref(), Some("environment.map"));
    }

    #[test]
    fn asset_uri_without_bundle_dir_is_rejected() {
        let mut node = canvas3d_node_with_map("asset://tex.png");
        let d = resolve_widget_assets(&mut node, None);
        assert_eq!(d[0].code, "asset_path_rejected");
    }

    #[test]
    fn forwards_js_recorder_diagnostics() {
        let mut node = WidgetNode {
            kind: NodeKind::Box,
            children: vec![canvas3d_node_with_map("data:x")],
            ..Default::default()
        };
        node.children[0].scene3d.as_mut().unwrap().diagnostics =
            vec![Diagnostic::warning("unknown_prop", "unknown prop `metalnes`")];
        let d = resolve_widget_assets(&mut node, None);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].code, "unknown_prop");
        assert!(node.children[0].scene3d.as_ref().unwrap().diagnostics.is_empty());
    }

    #[test]
    fn arbitrary_uris_never_escape_assets_dir() {
        use proptest::prelude::*;
        let b = tmp_bundle("prop");
        let assets_root = b.0.join("assets").canonicalize().unwrap();
        let seg = prop_oneof![
            Just("..".to_string()),
            Just(".".to_string()),
            Just("tex.png".to_string()),
            Just("sub".to_string()),
            Just("%2e%2e".to_string()),
            Just(r"..\secret.txt".to_string()),
            "[a-zA-Z0-9._/\\\\:%-]{0,12}",
        ];
        let scheme = prop_oneof![
            Just("asset://"),
            Just("file:///"),
            Just("http://localhost/"),
            Just(r"\\server\share\"),
            Just(r"C:\"),
            Just(""),
        ];
        let mut runner = proptest::test_runner::TestRunner::new(proptest::test_runner::Config {
            cases: 192,
            failure_persistence: None,
            ..Default::default()
        });
        runner
            .run(&(scheme, prop::collection::vec(seg, 0..=4)), |(prefix, parts)| {
                let uri = format!("{prefix}{}", parts.join("/"));
                let mut node = canvas3d_node_with_map(&uri);
                let _diags = resolve_widget_assets(&mut node, Some(&b.0));
                if let Some(resolved) = node.scene3d.as_ref().unwrap().meshes[0].map.as_deref() {
                    prop_assert!(
                        resolved.starts_with("data:")
                            || Path::new(resolved)
                                .canonicalize()
                                .is_ok_and(|p| p.starts_with(&assets_root)),
                        "uri `{uri}` escaped assets dir -> `{resolved}`"
                    );
                }
                Ok(())
            })
            .unwrap();
    }
}
