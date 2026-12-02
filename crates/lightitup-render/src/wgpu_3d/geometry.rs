//! Unit-sized procedural primitives (three.js construction, wgpu top-left UVs), custom geometry,
//! tangent generation and wireframe edges.

use bytemuck::{Pod, Zeroable};
use lightitup_protocol::{Diagnostic, Geometry3dSpec, Mesh3dSpec};

use super::{SUPPORTED_3D_PRIMITIVES, cross3, dot3, norm3, sub3};

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub(crate) struct Vertex3d {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub tangent: [f32; 4],
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Geometry {
    pub vertices: Vec<Vertex3d>,
    pub indices: Vec<u32>,
}

const MAX_CUSTOM_VERTICES: usize = 1_000_000;
const TAU: f32 = std::f32::consts::TAU;
const PI: f32 = std::f32::consts::PI;

/// Validated positive size: missing → default; non-finite or ≤ 0 → clamped to 1e-4 with a warning.
fn size(v: Option<f32>, default: f32, field: &str, diags: &mut Vec<Diagnostic>) -> f32 {
    match v {
        None => default,
        Some(x) if x.is_finite() && x > 0.0 => x,
        Some(x) => {
            diags.push(
                Diagnostic::warning("invalid_value", format!("`{field}` must be a positive finite number, got {x}"))
                    .with_hint(format!("using 0.0001; the unit default for `{field}` is {default}")),
            );
            1e-4
        }
    }
}

fn segs(v: Option<u32>, default: u32, lo: u32, hi: u32, diags: &mut Vec<Diagnostic>) -> u32 {
    let s = v.unwrap_or(default);
    if s < lo || s > hi {
        diags.push(
            Diagnostic::warning("invalid_value", format!("`segments` {s} is outside {lo}..={hi}"))
                .with_hint(format!("clamped to {}", s.clamp(lo, hi))),
        );
    }
    s.clamp(lo, hi)
}

pub(crate) fn build_primitive(mesh: &Mesh3dSpec, diags: &mut Vec<Diagnostic>) -> Option<Geometry> {
    let name = mesh.primitive.trim().to_ascii_lowercase();
    let mut g = match name.as_str() {
        "box" | "cube" => build_box(
            size(mesh.width, 1.0, "width", diags),
            size(mesh.height, 1.0, "height", diags),
            size(mesh.depth, 1.0, "depth", diags),
        ),
        "sphere" => {
            let n = segs(mesh.segments, 48, 4, 256, diags);
            build_sphere(size(mesh.radius, 0.5, "radius", diags), n, (n / 2).max(2))
        }
        "icosphere" => build_icosphere(size(mesh.radius, 0.5, "radius", diags), segs(mesh.segments, 3, 0, 5, diags)),
        "torus" => {
            let n = segs(mesh.segments, 64, 3, 256, diags);
            build_torus(
                size(mesh.radius, 0.35, "radius", diags),
                size(mesh.tube, 0.15, "tube", diags),
                (n / 3).clamp(3, 96),
                n,
            )
        }
        "cylinder" => {
            let r = size(mesh.radius, 0.5, "radius", diags);
            build_cylinder(r, r, size(mesh.height, 1.0, "height", diags), segs(mesh.segments, 48, 3, 256, diags))
        }
        "cone" => build_cylinder(
            0.0,
            size(mesh.radius, 0.5, "radius", diags),
            size(mesh.height, 1.0, "height", diags),
            segs(mesh.segments, 48, 3, 256, diags),
        ),
        "octahedron" => build_octahedron(size(mesh.radius, 0.5, "radius", diags)),
        "plane" => build_plane(size(mesh.width, 1.0, "width", diags), size(mesh.height, 1.0, "height", diags)),
        "ring" => build_ring(
            size(mesh.inner_radius, 0.25, "innerRadius", diags),
            size(mesh.radius, 0.5, "radius", diags),
            segs(mesh.segments, 64, 3, 256, diags),
        ),
        _ => {
            diags.push(
                Diagnostic::error(
                    "unknown_primitive",
                    format!("unknown primitive `{}`; valid: {}", mesh.primitive, SUPPORTED_3D_PRIMITIVES.join(", ")),
                )
                .with_hint("use ctx.geometry(...) for custom meshes or ctx.model(...) for glTF files"),
            );
            return None;
        }
    };
    compute_tangents(&mut g);
    Some(g)
}

pub(crate) fn build_custom(spec: &Geometry3dSpec, diags: &mut Vec<Diagnostic>) -> Option<Geometry> {
    let bad = |diags: &mut Vec<Diagnostic>, msg: String| {
        diags.push(Diagnostic::error("invalid_geometry", msg));
        None
    };
    if spec.positions.is_empty() || spec.positions.len() % 3 != 0 {
        return bad(diags, format!("`positions` length {} must be a non-zero multiple of 3", spec.positions.len()));
    }
    let n = spec.positions.len() / 3;
    if n > MAX_CUSTOM_VERTICES {
        return bad(diags, format!("{n} vertices exceeds the {MAX_CUSTOM_VERTICES} limit"));
    }
    if !spec.normals.is_empty() && spec.normals.len() != spec.positions.len() {
        return bad(diags, format!("`normals` length {} must equal `positions` length {}", spec.normals.len(), spec.positions.len()));
    }
    if !spec.uvs.is_empty() && spec.uvs.len() != n * 2 {
        return bad(diags, format!("`uvs` length {} must be 2 × vertex count ({})", spec.uvs.len(), n * 2));
    }
    if spec.positions.iter().chain(&spec.normals).chain(&spec.uvs).any(|v| !v.is_finite()) {
        return bad(diags, "geometry contains NaN or Infinity".into());
    }
    let indices: Vec<u32> = if spec.indices.is_empty() { (0..n as u32).collect() } else { spec.indices.clone() };
    if indices.len() % 3 != 0 {
        return bad(diags, format!("index count {} must be a multiple of 3", indices.len()));
    }
    if let Some(i) = indices.iter().find(|&&i| i as usize >= n) {
        return bad(diags, format!("index {i} is out of range for {n} vertices"));
    }
    let mut g = Geometry {
        vertices: (0..n)
            .map(|i| Vertex3d {
                position: [spec.positions[i * 3], spec.positions[i * 3 + 1], spec.positions[i * 3 + 2]],
                normal: if spec.normals.is_empty() {
                    [0.0; 3]
                } else {
                    norm3([spec.normals[i * 3], spec.normals[i * 3 + 1], spec.normals[i * 3 + 2]])
                },
                uv: if spec.uvs.is_empty() { [0.0; 2] } else { [spec.uvs[i * 2], spec.uvs[i * 2 + 1]] },
                tangent: [1.0, 0.0, 0.0, 1.0],
            })
            .collect(),
        indices,
    };
    if spec.normals.is_empty() {
        // Area-weighted smooth normals (unnormalized cross products carry the weight).
        let mut acc = vec![[0.0f32; 3]; n];
        for t in g.indices.chunks_exact(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| g.vertices[i as usize].position);
            let fnrm = cross3(sub3(b, a), sub3(c, a));
            for &i in t {
                let s = &mut acc[i as usize];
                s[0] += fnrm[0];
                s[1] += fnrm[1];
                s[2] += fnrm[2];
            }
        }
        for (v, a) in g.vertices.iter_mut().zip(acc) {
            v.normal = norm3(a);
        }
    }
    compute_tangents(&mut g);
    Some(g)
}

/// Per-triangle UV-derivative tangents, accumulated, Gram–Schmidt orthonormalized; `w` = handedness.
pub(crate) fn compute_tangents(g: &mut Geometry) {
    let n = g.vertices.len();
    let mut tan = vec![[0.0f32; 3]; n];
    let mut bit = vec![[0.0f32; 3]; n];
    for t in g.indices.chunks_exact(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| g.vertices[i as usize]);
        let e1 = sub3(b.position, a.position);
        let e2 = sub3(c.position, a.position);
        let (du1, dv1) = (b.uv[0] - a.uv[0], b.uv[1] - a.uv[1]);
        let (du2, dv2) = (c.uv[0] - a.uv[0], c.uv[1] - a.uv[1]);
        let det = du1 * dv2 - du2 * dv1;
        if det.abs() < 1e-12 {
            continue;
        }
        let r = 1.0 / det;
        let s = [(e1[0] * dv2 - e2[0] * dv1) * r, (e1[1] * dv2 - e2[1] * dv1) * r, (e1[2] * dv2 - e2[2] * dv1) * r];
        let tt = [(e2[0] * du1 - e1[0] * du2) * r, (e2[1] * du1 - e1[1] * du2) * r, (e2[2] * du1 - e1[2] * du2) * r];
        for &i in t {
            for k in 0..3 {
                tan[i as usize][k] += s[k];
                bit[i as usize][k] += tt[k];
            }
        }
    }
    for (i, v) in g.vertices.iter_mut().enumerate() {
        let nn = v.normal;
        let d = dot3(nn, tan[i]);
        let mut t = [tan[i][0] - nn[0] * d, tan[i][1] - nn[1] * d, tan[i][2] - nn[2] * d];
        if dot3(t, t) < 1e-12 {
            // Degenerate UVs (poles, cone apex): any perpendicular keeps the TBN valid.
            let helper = if nn[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
            t = cross3(helper, nn);
            t = cross3(nn, t);
        }
        let t = norm3(t);
        let w = if dot3(cross3(nn, t), bit[i]) < 0.0 { -1.0 } else { 1.0 };
        v.tangent = [t[0], t[1], t[2], w];
    }
}

pub(crate) fn wireframe_indices(g: &Geometry, primitive: &str) -> Vec<u32> {
    if matches!(primitive.trim().to_ascii_lowercase().as_str(), "box" | "cube" | "plane") {
        // Quad faces: outline each 4-vertex face, skipping the triangulation diagonal.
        return g
            .vertices
            .chunks_exact(4)
            .enumerate()
            .flat_map(|(f, _)| {
                let b = f as u32 * 4;
                [b, b + 1, b + 1, b + 2, b + 2, b + 3, b + 3, b]
            })
            .collect();
    }
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for t in g.indices.chunks_exact(3) {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            if seen.insert((a.min(b), a.max(b))) {
                out.extend([a, b]);
            }
        }
    }
    out
}

fn v(position: [f32; 3], normal: [f32; 3], uv: [f32; 2]) -> Vertex3d {
    Vertex3d { position, normal, uv, tangent: [1.0, 0.0, 0.0, 1.0] }
}

/// Quad face centered at `c`; `u × v = n` so (0,1,2),(0,2,3) is CCW seen from outside.
fn push_face(g: &mut Geometry, c: [f32; 3], u: [f32; 3], vv: [f32; 3], hw: f32, hh: f32) {
    let n = cross3(u, vv);
    let base = g.vertices.len() as u32;
    for (x, y) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let p = [
            c[0] + u[0] * x * hw + vv[0] * y * hh,
            c[1] + u[1] * x * hw + vv[1] * y * hh,
            c[2] + u[2] * x * hw + vv[2] * y * hh,
        ];
        g.vertices.push(v(p, n, [(x + 1.0) * 0.5, 1.0 - (y + 1.0) * 0.5]));
    }
    g.indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
}

fn build_box(w: f32, h: f32, d: f32) -> Geometry {
    let (hx, hy, hz) = (w * 0.5, h * 0.5, d * 0.5);
    let mut g = Geometry::default();
    push_face(&mut g, [hx, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0], hz, hy);
    push_face(&mut g, [-hx, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0], hz, hy);
    push_face(&mut g, [0.0, hy, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0], hx, hz);
    push_face(&mut g, [0.0, -hy, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], hx, hz);
    push_face(&mut g, [0.0, 0.0, hz], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], hx, hy);
    push_face(&mut g, [0.0, 0.0, -hz], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], hx, hy);
    g
}

fn build_plane(w: f32, h: f32) -> Geometry {
    let mut g = Geometry::default();
    push_face(&mut g, [0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], w * 0.5, h * 0.5);
    g
}

/// three.js `SphereGeometry` construction; v = 0 at the north pole (wgpu top-left UV origin).
fn build_sphere(r: f32, cols: u32, rows: u32) -> Geometry {
    let mut g = Geometry::default();
    for iy in 0..=rows {
        let vv = iy as f32 / rows as f32;
        let theta = vv * PI;
        for ix in 0..=cols {
            let u = ix as f32 / cols as f32;
            let phi = u * TAU;
            let n = [-phi.cos() * theta.sin(), theta.cos(), phi.sin() * theta.sin()];
            g.vertices.push(v([n[0] * r, n[1] * r, n[2] * r], n, [u, vv]));
        }
    }
    let row = cols + 1;
    for iy in 0..rows {
        for ix in 0..cols {
            let a = iy * row + ix + 1;
            let b = iy * row + ix;
            let c = (iy + 1) * row + ix;
            let d = (iy + 1) * row + ix + 1;
            if iy != 0 {
                g.indices.extend([a, b, d]);
            }
            if iy != rows - 1 {
                g.indices.extend([b, c, d]);
            }
        }
    }
    g
}

fn build_icosphere(r: f32, subdiv: u32) -> Geometry {
    let t = (1.0 + 5.0f32.sqrt()) * 0.5;
    let mut pts: Vec<[f32; 3]> = [
        [-1.0, t, 0.0], [1.0, t, 0.0], [-1.0, -t, 0.0], [1.0, -t, 0.0],
        [0.0, -1.0, t], [0.0, 1.0, t], [0.0, -1.0, -t], [0.0, 1.0, -t],
        [t, 0.0, -1.0], [t, 0.0, 1.0], [-t, 0.0, -1.0], [-t, 0.0, 1.0],
    ]
    .into_iter()
    .map(norm3)
    .collect();
    let mut faces: Vec<[u32; 3]> = vec![
        [0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11],
        [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8],
        [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9],
        [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1],
    ];
    for _ in 0..subdiv {
        let mut cache = std::collections::HashMap::new();
        let mut mid = |a: u32, b: u32, pts: &mut Vec<[f32; 3]>| -> u32 {
            *cache.entry((a.min(b), a.max(b))).or_insert_with(|| {
                let (pa, pb) = (pts[a as usize], pts[b as usize]);
                pts.push(norm3([pa[0] + pb[0], pa[1] + pb[1], pa[2] + pb[2]]));
                pts.len() as u32 - 1
            })
        };
        faces = faces
            .iter()
            .flat_map(|&[a, b, c]| {
                let (ab, bc, ca) = (mid(a, b, &mut pts), mid(b, c, &mut pts), mid(c, a, &mut pts));
                [[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]
            })
            .collect();
    }
    let mut g = Geometry::default();
    for n in &pts {
        let u = 0.5 + n[2].atan2(-n[0]) / TAU;
        let vv = n[1].clamp(-1.0, 1.0).acos() / PI;
        g.vertices.push(v([n[0] * r, n[1] * r, n[2] * r], *n, [u.clamp(0.0, 1.0), vv]));
    }
    for [a, b, c] in faces {
        g.indices.extend(orient(&g, [a, b, c]));
    }
    g
}

/// Reorders a triangle so its winding agrees with its vertex normals.
fn orient(g: &Geometry, [a, b, c]: [u32; 3]) -> [u32; 3] {
    let [pa, pb, pc] = [a, b, c].map(|i| g.vertices[i as usize].position);
    let n = cross3(sub3(pb, pa), sub3(pc, pa));
    let na = g.vertices[a as usize].normal;
    if dot3(n, na) < 0.0 { [a, c, b] } else { [a, b, c] }
}

/// three.js `TorusGeometry`: ring of radius `radius` around Z, tube radius `tube`.
fn build_torus(radius: f32, tube: f32, radial: u32, tubular: u32) -> Geometry {
    let mut g = Geometry::default();
    for j in 0..=radial {
        for i in 0..=tubular {
            let u = i as f32 / tubular as f32 * TAU;
            let vv = j as f32 / radial as f32 * TAU;
            let p = [(radius + tube * vv.cos()) * u.cos(), (radius + tube * vv.cos()) * u.sin(), tube * vv.sin()];
            let c = [radius * u.cos(), radius * u.sin(), 0.0];
            g.vertices.push(v(p, norm3(sub3(p, c)), [i as f32 / tubular as f32, j as f32 / radial as f32]));
        }
    }
    let row = tubular + 1;
    for j in 1..=radial {
        for i in 1..=tubular {
            let a = row * j + i - 1;
            let b = row * (j - 1) + i - 1;
            let c = row * (j - 1) + i;
            let d = row * j + i;
            g.indices.extend([a, b, d, b, c, d]);
        }
    }
    g
}

/// three.js `CylinderGeometry` (open top when `r_top == 0`, i.e. a cone).
fn build_cylinder(r_top: f32, r_bot: f32, h: f32, segs: u32) -> Geometry {
    let mut g = Geometry::default();
    let half = h * 0.5;
    let slope = (r_bot - r_top) / h;
    for y in 0..=1u32 {
        let vv = y as f32;
        let r = vv * (r_bot - r_top) + r_top;
        for x in 0..=segs {
            let u = x as f32 / segs as f32;
            let th = u * TAU;
            let (s, c) = th.sin_cos();
            g.vertices.push(v([r * s, -vv * h + half, r * c], norm3([s, slope, c]), [u, vv]));
        }
    }
    let row = segs + 1;
    for x in 0..segs {
        let (a, b, c, d) = (x, row + x, row + x + 1, x + 1);
        g.indices.extend([a, b, d, b, c, d]);
    }
    for (top, r) in [(true, r_top), (false, r_bot)] {
        if r <= 0.0 {
            continue;
        }
        let sign = if top { 1.0 } else { -1.0 };
        let center_start = g.vertices.len() as u32;
        for _ in 0..segs {
            g.vertices.push(v([0.0, half * sign, 0.0], [0.0, sign, 0.0], [0.5, 0.5]));
        }
        let ring_start = g.vertices.len() as u32;
        for x in 0..=segs {
            let th = x as f32 / segs as f32 * TAU;
            let (s, c) = th.sin_cos();
            g.vertices.push(v([r * s, half * sign, r * c], [0.0, sign, 0.0], [c * 0.5 + 0.5, s * 0.5 * sign + 0.5]));
        }
        for x in 0..segs {
            let (c, i) = (center_start + x, ring_start + x);
            g.indices.extend(if top { [i, i + 1, c] } else { [i + 1, i, c] });
        }
    }
    g
}

fn build_octahedron(r: f32) -> Geometry {
    let p = [[r, 0.0, 0.0], [-r, 0.0, 0.0], [0.0, r, 0.0], [0.0, -r, 0.0], [0.0, 0.0, r], [0.0, 0.0, -r]];
    let faces = [[0, 2, 4], [0, 4, 3], [0, 3, 5], [0, 5, 2], [1, 2, 5], [1, 5, 3], [1, 3, 4], [1, 4, 2]];
    let mut g = Geometry::default();
    for f in faces {
        let [a, b, c] = f.map(|i: usize| p[i]);
        let mut n = norm3(cross3(sub3(b, a), sub3(c, a)));
        let centroid = [a[0] + b[0] + c[0], a[1] + b[1] + c[1], a[2] + b[2] + c[2]];
        let (b, c) = if dot3(n, centroid) < 0.0 {
            n = [-n[0], -n[1], -n[2]];
            (c, b)
        } else {
            (b, c)
        };
        let base = g.vertices.len() as u32;
        g.vertices.push(v(a, n, [0.5, 0.0]));
        g.vertices.push(v(b, n, [0.0, 1.0]));
        g.vertices.push(v(c, n, [1.0, 1.0]));
        g.indices.extend([base, base + 1, base + 2]);
    }
    g
}

/// three.js `RingGeometry` in XY facing +Z.
fn build_ring(inner: f32, outer: f32, segs: u32) -> Geometry {
    let mut g = Geometry::default();
    let inner = inner.min(outer * 0.999);
    for j in 0..=1u32 {
        let r = inner + j as f32 * (outer - inner);
        for i in 0..=segs {
            let th = i as f32 / segs as f32 * TAU;
            let (x, y) = (r * th.cos(), r * th.sin());
            g.vertices.push(v([x, y, 0.0], [0.0, 0.0, 1.0], [(x / outer + 1.0) * 0.5, 1.0 - (y / outer + 1.0) * 0.5]));
        }
    }
    for i in 0..segs {
        let (a, b, c, d) = (i, i + segs + 1, i + segs + 2, i + 1);
        g.indices.extend([a, b, d, b, c, d]);
    }
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prim(p: &str) -> Mesh3dSpec {
        Mesh3dSpec { primitive: p.to_string(), ..Default::default() }
    }

    #[test]
    fn every_primitive_winds_outward_ccw() {
        // Winding must agree with the (analytically outward) vertex normals, otherwise
        // `FrontFace::Ccw` + `Face::Back` culls the visible side.
        for p in SUPPORTED_3D_PRIMITIVES {
            let g = build_primitive(&prim(p), &mut vec![]).unwrap();
            assert!(!g.indices.is_empty(), "{p} has no triangles");
            for t in g.indices.chunks_exact(3) {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| g.vertices[i as usize]);
                let n = cross3(sub3(b.position, a.position), sub3(c.position, a.position));
                if dot3(n, n) < 1e-12 {
                    continue;
                }
                let avg = [
                    a.normal[0] + b.normal[0] + c.normal[0],
                    a.normal[1] + b.normal[1] + c.normal[1],
                    a.normal[2] + b.normal[2] + c.normal[2],
                ];
                assert!(dot3(n, avg) > 0.0, "{p} has a triangle wound against its normals");
            }
        }
        // Planar primitives face +Z.
        for p in ["plane", "ring"] {
            let g = build_primitive(&prim(p), &mut vec![]).unwrap();
            assert!(g.vertices.iter().all(|v| v.normal == [0.0, 0.0, 1.0]), "{p} must face +Z");
        }
    }

    #[test]
    fn every_primitive_fits_unit_box_and_has_uv_tangent() {
        for p in SUPPORTED_3D_PRIMITIVES {
            let g = build_primitive(&prim(p), &mut vec![]).unwrap();
            let mut max_extent = 0.0f32;
            for v in &g.vertices {
                for c in v.position {
                    assert!(c.abs() <= 0.5 + 1e-4, "{p} vertex outside unit box: {:?}", v.position);
                    max_extent = max_extent.max(c.abs());
                }
                assert!((0.0..=1.0).contains(&v.uv[0]) && (0.0..=1.0).contains(&v.uv[1]), "{p} uv {:?}", v.uv);
                let t = [v.tangent[0], v.tangent[1], v.tangent[2]];
                assert!((dot3(t, t).sqrt() - 1.0).abs() < 1e-3, "{p} tangent not unit: {:?}", v.tangent);
                assert!(dot3(t, v.normal).abs() < 1e-3, "{p} tangent not perpendicular to normal");
                assert!(v.tangent[3] == 1.0 || v.tangent[3] == -1.0);
            }
            assert!(max_extent > 0.45, "{p} should fill the unit box, max extent {max_extent}");
        }
    }

    #[test]
    fn unknown_primitive_is_an_error_diagnostic() {
        let mut d = vec![];
        assert!(build_primitive(&prim("sphear"), &mut d).is_none());
        assert_eq!(d[0].code, "unknown_primitive");
        assert_eq!(d[0].severity, lightitup_protocol::Severity::Error);
        assert!(d[0].message.contains("sphere"));
    }

    #[test]
    fn explicit_size_params_override_unit_defaults() {
        let g = build_primitive(&Mesh3dSpec { radius: Some(2.0), ..prim("sphere") }, &mut vec![]).unwrap();
        let max = g.vertices.iter().map(|v| v.position[1]).fold(f32::MIN, f32::max);
        assert!((max - 2.0).abs() < 1e-3);
        let g = build_primitive(&Mesh3dSpec { width: Some(4.0), ..prim("box") }, &mut vec![]).unwrap();
        let max = g.vertices.iter().map(|v| v.position[0]).fold(f32::MIN, f32::max);
        assert!((max - 2.0).abs() < 1e-4);
    }

    #[test]
    fn custom_geometry_computes_normals_and_rejects_bad_indices() {
        let tri = Geometry3dSpec {
            positions: vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0],
            ..Default::default()
        };
        let g = build_custom(&tri, &mut vec![]).unwrap();
        assert_eq!(g.indices, vec![0, 1, 2]);
        for v in &g.vertices {
            assert!((v.normal[2] - 1.0).abs() < 1e-5, "normal {:?}", v.normal);
        }
        let mut d = vec![];
        let bad = Geometry3dSpec { indices: vec![0, 1, 9], ..tri.clone() };
        assert!(build_custom(&bad, &mut d).is_none());
        assert_eq!(d[0].code, "invalid_geometry");
        let mut d = vec![];
        let ragged = Geometry3dSpec { positions: vec![0.0, 1.0], ..Default::default() };
        assert!(build_custom(&ragged, &mut d).is_none());
        assert_eq!(d[0].code, "invalid_geometry");
    }

    #[test]
    fn degenerate_params_clamp_with_warning() {
        for segs in [0u32, 100_000] {
            let mut d = vec![];
            let g = build_primitive(&Mesh3dSpec { segments: Some(segs), ..prim("sphere") }, &mut d);
            assert!(g.is_some());
            assert_eq!(d[0].code, "invalid_value", "segments {segs}");
        }
        let mut d = vec![];
        let g = build_primitive(&Mesh3dSpec { radius: Some(-1.0), ..prim("sphere") }, &mut d);
        assert!(g.is_some());
        assert_eq!(d[0].code, "invalid_value");
        let mut d = vec![];
        assert!(build_primitive(&Mesh3dSpec { radius: Some(f32::NAN), ..prim("sphere") }, &mut d).is_some());
        assert_eq!(d[0].code, "invalid_value");
    }

    #[test]
    fn wireframe_box_has_twelve_edges() {
        let g = build_primitive(&prim("box"), &mut vec![]).unwrap();
        // 6 faces × 4 edges (faces don't share vertices).
        assert_eq!(wireframe_indices(&g, "box").len(), 6 * 4 * 2);
        let g = build_primitive(&prim("octahedron"), &mut vec![]).unwrap();
        assert_eq!(wireframe_indices(&g, "octahedron").len() % 2, 0);
    }

    #[test]
    fn tangents_follow_uv_u_direction() {
        let mut g = build_primitive(&prim("plane"), &mut vec![]).unwrap();
        compute_tangents(&mut g);
        for v in &g.vertices {
            assert!((v.tangent[0] - 1.0).abs() < 1e-4, "plane tangent should be +X, got {:?}", v.tangent);
        }
    }

    mod prop_tests {
        use super::*;
        use crate::wgpu_3d::SUPPORTED_3D_PRIMITIVES;
        use proptest::prelude::*;

        fn cfg() -> ProptestConfig {
            ProptestConfig {
                cases: 128,
                failure_persistence: None,
                ..ProptestConfig::default()
            }
        }

        fn param_edge() -> impl Strategy<Value = Option<f32>> {
            prop_oneof![
                Just(None),
                Just(Some(0.0)),
                Just(Some(-2.0)),
                Just(Some(f32::NAN)),
                (0.01f32..=10.0).prop_map(Some),
            ]
        }

        proptest! {
            #![proptest_config(cfg())]

            #[test]
            fn all_primitives_valid_indices_and_unit_normals(
                prim_idx in 0..SUPPORTED_3D_PRIMITIVES.len(),
                segs in prop::option::of(0u32..=24),
                radius in param_edge(),
                height in param_edge(),
                width in param_edge(),
                depth in param_edge(),
                tube in param_edge(),
                inner_radius in param_edge(),
            ) {
                let m = Mesh3dSpec {
                    primitive: SUPPORTED_3D_PRIMITIVES[prim_idx].into(),
                    segments: segs,
                    radius,
                    height,
                    width,
                    depth,
                    tube,
                    inner_radius,
                    ..Default::default()
                };
                let mut diags = Vec::new();
                let geo = build_primitive(&m, &mut diags).expect("known primitive builds");
                prop_assert!(!geo.vertices.is_empty());
                prop_assert!(geo.indices.len() % 3 == 0);
                let n = geo.vertices.len() as u32;
                prop_assert!(geo.indices.iter().all(|&i| i < n));
                for v in &geo.vertices {
                    prop_assert!(v.position.iter().chain(&v.normal).chain(&v.uv).chain(&v.tangent).all(|x| x.is_finite()));
                    let nlen = dot3(v.normal, v.normal).sqrt();
                    prop_assert!((nlen - 1.0).abs() < 1e-3, "normal len {nlen}");
                }
                let lines = wireframe_indices(&geo, &m.primitive);
                prop_assert!(lines.len() % 2 == 0);
                prop_assert!(lines.iter().all(|&i| i < n));
            }

            #[test]
            fn build_custom_never_panics_and_bounds_indices(
                positions in prop::collection::vec(-50.0f32..=50.0, 0..=30),
                normals in prop::collection::vec(-5.0f32..=5.0, 0..=30),
                uvs in prop::collection::vec(-2.0f32..=2.0, 0..=20),
                indices in prop::collection::vec(0u32..=20, 0..=30),
            ) {
                let spec = Geometry3dSpec { positions, normals, uvs, indices };
                let mut diags = Vec::new();
                if let Some(geo) = build_custom(&spec, &mut diags) {
                    prop_assert!(geo.indices.len() % 3 == 0);
                    let n = geo.vertices.len() as u32;
                    prop_assert!(geo.indices.iter().all(|&i| i < n));
                    for v in &geo.vertices {
                        prop_assert!(v.position.iter().chain(&v.normal).chain(&v.uv).chain(&v.tangent).all(|x| x.is_finite()));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod bend_conformance {
    use super::*;

    fn prim(name: &str) -> Mesh3dSpec {
        Mesh3dSpec { primitive: name.into(), ..Default::default() }
    }

    #[test]
    fn every_primitive_has_well_formed_triangles() {
        for name in SUPPORTED_3D_PRIMITIVES {
            let g = build_primitive(&prim(name), &mut vec![]).unwrap();
            let n = g.vertices.len() as u32;
            assert!(n > 0, "{name}: no vertices");
            assert_eq!(g.indices.len() % 3, 0, "{name}: index count not a multiple of 3");
            assert!(g.indices.iter().all(|&i| i < n), "{name}: index out of range");
            assert!(g.vertices.iter().all(|v| {
                v.position.iter().chain(&v.normal).chain(&v.uv).chain(&v.tangent).all(|x| x.is_finite())
            }));
        }
    }

    #[test]
    fn wireframe_is_even_and_has_unique_undirected_edges() {
        for name in SUPPORTED_3D_PRIMITIVES {
            let g = build_primitive(&prim(name), &mut vec![]).unwrap();
            let lines = wireframe_indices(&g, name);
            let n = g.vertices.len() as u32;
            assert_eq!(lines.len() % 2, 0, "{name}: odd wireframe length");
            assert!(lines.iter().all(|&i| i < n), "{name}: wireframe index out of range");
            let mut seen = std::collections::HashSet::new();
            for p in lines.chunks_exact(2) {
                let e = (p[0].min(p[1]), p[0].max(p[1]));
                assert!(seen.insert(e), "{name}: duplicate undirected edge {e:?}");
            }
        }
    }

    fn valid_tri() -> Geometry3dSpec {
        Geometry3dSpec {
            positions: vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0],
            ..Default::default()
        }
    }

    #[test]
    fn build_custom_rejects_every_declared_defect() {
        let rejects = |spec: Geometry3dSpec| {
            let mut d = vec![];
            assert!(build_custom(&spec, &mut d).is_none());
            assert!(d.iter().any(|x| x.code == "invalid_geometry"));
        };
        rejects(Geometry3dSpec { positions: vec![], ..Default::default() });
        rejects(Geometry3dSpec { positions: vec![0.0, 0.0], ..Default::default() });
        rejects(Geometry3dSpec { positions: vec![0.0; 6], ..Default::default() }); // 2 vertices -> index count 2
        rejects(Geometry3dSpec { normals: vec![0.0; 6], ..valid_tri() });
        rejects(Geometry3dSpec { uvs: vec![0.0; 4], ..valid_tri() });
        rejects(Geometry3dSpec { positions: vec![0.0, 0.0, f32::NAN], ..Default::default() });
        rejects(Geometry3dSpec { normals: vec![0.0, f32::INFINITY, 0.0], ..valid_tri() });
        rejects(Geometry3dSpec { uvs: vec![0.0, f32::NEG_INFINITY], ..valid_tri() });
        rejects(Geometry3dSpec { indices: vec![0, 1, 3], ..valid_tri() });
        rejects(Geometry3dSpec { indices: vec![0, 1], ..valid_tri() });
        let too_many = vec![0.0f32; 3 * (MAX_CUSTOM_VERTICES + 1)];
        rejects(Geometry3dSpec { positions: too_many, ..Default::default() });
    }

    #[test]
    fn build_custom_accepts_valid_mesh_and_computes_normals() {
        let g = build_custom(&valid_tri(), &mut vec![]).unwrap();
        assert_eq!(g.indices, vec![0, 1, 2]);
        assert!(g.vertices.iter().all(|v| (v.normal[2] - 1.0).abs() < 1e-5));
    }
}
