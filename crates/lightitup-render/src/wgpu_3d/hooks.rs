//! Agent WGSL hooks: assembly around the PBR shader + math library, naga validation, and
//! mapping compiler errors back to the agent's own line numbers.

use lightitup_protocol::Diagnostic;

use super::PBR_WGSL;

pub(crate) const LIB_WGSL: &str = include_str!("shaders/lib.wgsl");
const HOOK_MARKER: &str = "//__SURFACE_HOOK__";

const SURFACE_CONTRACT: &str = "fn surface(s: SurfaceIn) -> Surface";

/// Splices the agent hook (after the math library) into the PBR shader.
/// Returns the full source and how many lines precede the agent's first line.
pub(crate) fn assemble_surface_wgsl(agent: &str) -> (String, u32) {
    let at = PBR_WGSL.find(HOOK_MARKER).expect("pbr.wgsl has a hook marker");
    let prefix = format!("{}{LIB_WGSL}\n", &PBR_WGSL[..at]);
    let prefix_lines = prefix.matches('\n').count() as u32;
    let full = format!("{prefix}{agent}\n{}", &PBR_WGSL[at + HOOK_MARKER.len()..]);
    (full, prefix_lines)
}

/// Validates assembled WGSL with naga; errors inside the agent's code are reported with the
/// agent's own line/column and the offending line quoted in the hint.
pub(crate) fn validate_wgsl(src: &str, prefix_lines: u32, agent: &str, source: &str) -> Result<(), Diagnostic> {
    validate_wgsl_contract(src, prefix_lines, agent, source, SURFACE_CONTRACT)
}

/// Like [`validate_wgsl`] for any hook whose required signature is `contract`.
pub(crate) fn validate_wgsl_contract(src: &str, prefix_lines: u32, agent: &str, source: &str, contract: &str) -> Result<(), Diagnostic> {
    let (message, location) = match naga::front::wgsl::parse_str(src) {
        Err(e) => (e.message().to_string(), e.location(src)),
        Ok(module) => {
            let mut v = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all());
            match v.validate(&module) {
                Ok(_) => return Ok(()),
                Err(e) => {
                    let mut msg = e.as_inner().to_string();
                    let mut cause = std::error::Error::source(e.as_inner());
                    while let Some(c) = cause {
                        msg.push_str(": ");
                        msg.push_str(&c.to_string());
                        cause = c.source();
                    }
                    // Prefer the narrowest span (the offending expression, not the whole function).
                    let loc = e
                        .spans()
                        .map(|(span, _)| span.location(src))
                        .filter(|l| l.line_number > prefix_lines)
                        .min_by_key(|l| l.length)
                        .or_else(|| e.location(src));
                    (msg, loc)
                }
            }
        }
    };
    let agent_lines = agent.lines().count() as u32;
    let in_agent = location.filter(|l| l.line_number > prefix_lines && l.line_number <= prefix_lines + agent_lines);
    let d = match in_agent {
        Some(l) => {
            let line = l.line_number - prefix_lines;
            let quoted = agent.lines().nth(line as usize - 1).unwrap_or("").trim();
            Diagnostic::error("wgsl_compile_error", format!("{message} (line {line}:{})", l.line_position))
                .with_hint(format!("line {line}: `{quoted}`"))
        }
        None => Diagnostic::error(
            "wgsl_compile_error",
            format!("{message}; the hook must define `{contract}` exactly"),
        )
        .with_hint(if contract == SURFACE_CONTRACT {
            format!("start from: {SURFACE_CONTRACT} {{ var o = default_surface(s); /* edit o */ return o; }}")
        } else {
            format!("start from: {contract} {{ return vec3f(0.5); }}")
        }),
    };
    Err(d.with_source(source))
}

#[cfg(test)]
mod tests {
    use super::super::tests::{gpu, px};
    use super::*;
    use lightitup_protocol::{Camera3dSpec, Mesh3dSpec, Scene3dSpec, ToneMapping};

    const BAD_HOOK: &str = "fn surface(s: SurfaceIn) -> Surface {\n  var o = default_surface(s);\n  o.albedo = vec3f(1.0, 0.0);\n  return o;\n}";

    fn plane_scene(meshes: Vec<Mesh3dSpec>) -> Scene3dSpec {
        Scene3dSpec {
            camera: Camera3dSpec { position: [0.0, 0.0, 1.2], fov_deg: 45.0, ..Default::default() },
            ambient_intensity: std::f32::consts::PI,
            meshes,
            tone_mapping: ToneMapping::None,
            ..Default::default()
        }
    }

    #[test]
    fn valid_hook_assembles_and_validates() {
        let hook = "fn surface(s: SurfaceIn) -> Surface { var o = default_surface(s); o.albedo = vec3f(s.uv, s.local_pos.y * 0.5 + 0.5); return o; }";
        let (src, prefix) = assemble_surface_wgsl(hook);
        assert!(src.contains(hook) && prefix > 10);
        assert_eq!(src.lines().nth(prefix as usize).unwrap(), hook, "agent code starts right after the prefix");
        validate_wgsl(&src, prefix, hook, "mesh:0").unwrap();
    }

    #[test]
    fn fullscreen_shader_includes_shared_math_lib() {
        let wgsl = "let h = hash21(in.uv * 10.0) + fbm2(in.uv * 4.0, 3) * 0.5 + 0.5; return vec4<f32>(srgb_to_linear(vec3f(h)), 1.0);";
        let assembled = super::super::assemble_custom_wgsl(wgsl);
        let module = naga::front::wgsl::parse_str(&assembled).expect("fullscreen shader with math lib should parse");
        let mut v = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all());
        v.validate(&module).expect("fullscreen shader with math lib should validate");
    }

    #[test]
    fn hook_compile_error_reports_agent_line() {
        let (src, prefix) = assemble_surface_wgsl(BAD_HOOK);
        let d = validate_wgsl(&src, prefix, BAD_HOOK, "mesh:moon").unwrap_err();
        assert_eq!(d.code, "wgsl_compile_error");
        assert!(d.message.contains("line 3"), "{}", d.message);
        assert!(d.hint.as_deref().unwrap_or("").contains("o.albedo = vec3f(1.0, 0.0);"), "{:?}", d.hint);
        assert_eq!(d.source.as_deref(), Some("mesh:moon"));
    }

    #[test]
    fn missing_surface_fn_is_explained() {
        let hook = "fn surfce(s: SurfaceIn) -> Surface { return default_surface(s); }";
        let (src, prefix) = assemble_surface_wgsl(hook);
        let d = validate_wgsl(&src, prefix, hook, "mesh:0").unwrap_err();
        assert!(d.message.contains("fn surface(s: SurfaceIn) -> Surface"), "{}", d.message);
    }

    #[test]
    fn lib_noise_functions_compile() {
        let hook = r#"fn surface(s: SurfaceIn) -> Surface {
    var o = default_surface(s);
    let p2 = s.uv * 4.0;
    let p3 = s.world_pos * 3.0;
    var v = hash11(p2.x) + hash21(p2) + hash22(p2).x + hash31(p3) + hash33(p3).x;
    v += value_noise2(p2) + value_noise3(p3) + gradient_noise2(p2) + gradient_noise3(p3);
    v += simplex2(p2) + simplex3(p3) + fbm2(p2, 5) + fbm3(p3, 4);
    v += voronoi2(p2).x + voronoi3(p3).y + remap(v, 0.0, 1.0, 0.2, 0.8) + rotate2(p2, 0.5).x;
    o.albedo = linear_to_srgb(srgb_to_linear(vec3f(fract(v))));
    o.normal = perturb_normal(s.normal, s.world_pos, fbm3(p3, 3), 0.2);
    return o;
}"#;
        let (src, prefix) = assemble_surface_wgsl(hook);
        validate_wgsl(&src, prefix, hook, "mesh:0").unwrap_or_else(|d| panic!("{d:?}"));
    }

    #[test]
    fn surface_hook_sets_albedo_per_pixel() {
        let Some(mut r) = gpu() else { return };
        let hook = "fn surface(s: SurfaceIn) -> Surface { var o = default_surface(s); o.albedo = select(vec3f(0.0, 1.0, 0.0), vec3f(1.0, 0.0, 0.0), s.uv.x < 0.5); return o; }";
        let out = r
            .render_scene(&plane_scene(vec![Mesh3dSpec { primitive: "plane".into(), wgsl: Some(hook.into()), ..Default::default() }]), 64, 64)
            .unwrap();
        assert!(super::super::tests::noisy(&out.diagnostics).is_empty(), "{:?}", out.diagnostics);
        let (l, rr) = (px(&out.bgra, 64, 16, 32), px(&out.bgra, 64, 48, 32));
        assert!(l[2] > 200 && l[1] < 30, "left should be red: {l:?}");
        assert!(rr[1] > 200 && rr[2] < 30, "right should be green: {rr:?}");
    }

    #[test]
    fn bad_hook_renders_magenta_and_others_normally() {
        let Some(mut r) = gpu() else { return };
        let scene = plane_scene(vec![
            Mesh3dSpec { primitive: "plane".into(), position: [-0.25, 0.0, 0.0], width: Some(0.5), wgsl: Some(BAD_HOOK.into()), ..Default::default() },
            Mesh3dSpec { primitive: "plane".into(), position: [0.25, 0.0, 0.0], width: Some(0.5), color: "#00ff00".into(), ..Default::default() },
        ]);
        let out = r.render_scene(&scene, 64, 64).unwrap();
        let d = out.diagnostics.iter().find(|d| d.code == "wgsl_compile_error").expect("diagnostic");
        assert!(d.message.contains("line 3"), "{}", d.message);
        let (l, rr) = (px(&out.bgra, 64, 16, 32), px(&out.bgra, 64, 48, 32));
        assert!(l[2] > 200 && l[0] > 200 && l[1] < 30, "failed hook mesh should be magenta: {l:?}");
        assert!(rr[1] > 200 && rr[2] < 30, "other mesh renders normally: {rr:?}");
    }
}
