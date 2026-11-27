// Shared helpers for environment cubemap generation (one fullscreen pass per face / mip).
// GGX importance sampling + split-sum BRDF integration per Karis 2013 (UE4 course notes).

struct IblU {
    face: u32,
    mode: u32,
    roughness: f32,
    lod: f32,
    rot_cos: f32,
    rot_sin: f32,
    src_res: f32,
    _pad: f32,
};
@group(0) @binding(0) var<uniform> iu: IblU;

const IBL_PI: f32 = 3.141592653589793;

struct IblVsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> IblVsOut {
    var p = array<vec2<f32>, 3>(vec2<f32>(-1.0, -3.0), vec2<f32>(3.0, 1.0), vec2<f32>(-1.0, 1.0));
    var out: IblVsOut;
    out.pos = vec4<f32>(p[vid], 0.0, 1.0);
    out.uv = vec2<f32>(p[vid].x * 0.5 + 0.5, 0.5 - p[vid].y * 0.5);
    return out;
}

/// Cube face texel → world direction (D3D/Vulkan/GL face order +X −X +Y −Y +Z −Z).
fn face_dir(face: u32, uv: vec2<f32>) -> vec3<f32> {
    let s = uv.x * 2.0 - 1.0;
    let t = uv.y * 2.0 - 1.0;
    var d = vec3<f32>(0.0);
    switch (face) {
        case 0u: { d = vec3<f32>(1.0, -t, -s); }
        case 1u: { d = vec3<f32>(-1.0, -t, s); }
        case 2u: { d = vec3<f32>(s, 1.0, t); }
        case 3u: { d = vec3<f32>(s, -1.0, -t); }
        case 4u: { d = vec3<f32>(s, -t, 1.0); }
        default: { d = vec3<f32>(-s, -t, -1.0); }
    }
    return normalize(d);
}

/// Environment rotation about +Y (content turns by +angle).
fn env_rotate(d: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(iu.rot_cos * d.x - iu.rot_sin * d.z, d.y, iu.rot_sin * d.x + iu.rot_cos * d.z);
}

fn radical_inverse(bits_in: u32) -> f32 {
    var b = bits_in;
    b = (b << 16u) | (b >> 16u);
    b = ((b & 0x55555555u) << 1u) | ((b & 0xAAAAAAAAu) >> 1u);
    b = ((b & 0x33333333u) << 2u) | ((b & 0xCCCCCCCCu) >> 2u);
    b = ((b & 0x0F0F0F0Fu) << 4u) | ((b & 0xF0F0F0F0u) >> 4u);
    b = ((b & 0x00FF00FFu) << 8u) | ((b & 0xFF00FF00u) >> 8u);
    return f32(b) * 2.3283064365386963e-10;
}

fn hammersley(i: u32, n: u32) -> vec2<f32> {
    return vec2<f32>(f32(i) / f32(n), radical_inverse(i));
}

fn importance_sample_ggx(xi: vec2<f32>, n: vec3<f32>, alpha: f32) -> vec3<f32> {
    let phi = 2.0 * IBL_PI * xi.x;
    let cos_t = sqrt((1.0 - xi.y) / (1.0 + (alpha * alpha - 1.0) * xi.y));
    let sin_t = sqrt(1.0 - cos_t * cos_t);
    let h = vec3<f32>(sin_t * cos(phi), sin_t * sin(phi), cos_t);
    let up = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 0.0, 1.0), abs(n.z) < 0.999);
    let tx = normalize(cross(up, n));
    let ty = cross(n, tx);
    return normalize(tx * h.x + ty * h.y + n * h.z);
}

fn ibl_d_ggx(alpha: f32, n_o_h: f32) -> f32 {
    let a2 = alpha * alpha;
    let d = n_o_h * n_o_h * (a2 - 1.0) + 1.0;
    return a2 / (IBL_PI * d * d);
}
