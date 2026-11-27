// Final pass: exposure → tone mapping → linear→sRGB → premultiply.
// Tone mapping operators ported from three.js r160 `tonemapping_pars_fragment` (MIT, (c) three.js authors);
// Neutral is the Khronos PBR Neutral operator.

struct PostU {
    exposure: f32,
    mode: u32,      // 0 none, 1 neutral, 2 aces, 3 agx, 4 reinhard
    bloom_strength: f32,
    has_bg: u32,
};

@group(0) @binding(0) var hdr_tex: texture_2d<f32>;
@group(0) @binding(1) var<uniform> pu: PostU;
@group(0) @binding(2) var bloom_tex: texture_2d<f32>;
@group(0) @binding(3) var bloom_samp: sampler;
// Display-referred <shader> layer: composited under the tone-mapped scene, never tone-mapped.
@group(0) @binding(4) var bg_tex: texture_2d<f32>;

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
    var pos = array<vec2<f32>, 3>(vec2<f32>(-1.0, -3.0), vec2<f32>(3.0, 1.0), vec2<f32>(-1.0, 1.0));
    var out: VsOut;
    out.clip_pos = vec4<f32>(pos[vid], 0.0, 1.0);
    return out;
}

fn rrt_and_odt_fit(v: vec3<f32>) -> vec3<f32> {
    let a = v * (v + 0.0245786) - 0.000090537;
    let b = v * (0.983729 * v + 0.4329510) + 0.238081;
    return a / b;
}

fn aces_filmic(c_in: vec3<f32>) -> vec3<f32> {
    let aces_in = mat3x3<f32>(
        vec3<f32>(0.59719, 0.07600, 0.02840),
        vec3<f32>(0.35458, 0.90834, 0.13383),
        vec3<f32>(0.04823, 0.01566, 0.83777));
    let aces_out = mat3x3<f32>(
        vec3<f32>(1.60475, -0.10208, -0.00327),
        vec3<f32>(-0.53108, 1.10813, -0.07276),
        vec3<f32>(-0.07367, -0.00605, 1.07602));
    var c = c_in / 0.6;
    c = aces_in * c;
    c = rrt_and_odt_fit(c);
    c = aces_out * c;
    return saturate(c);
}

fn agx_contrast(x: vec3<f32>) -> vec3<f32> {
    let x2 = x * x;
    let x4 = x2 * x2;
    return 15.5 * x4 * x2 - 40.14 * x4 * x + 31.96 * x4 - 6.868 * x2 * x + 0.4298 * x2 + 0.1191 * x - 0.00232;
}

fn agx(c_in: vec3<f32>) -> vec3<f32> {
    let srgb_to_2020 = mat3x3<f32>(
        vec3<f32>(0.6274, 0.0691, 0.0164),
        vec3<f32>(0.3293, 0.9195, 0.0880),
        vec3<f32>(0.0433, 0.0113, 0.8956));
    let rec2020_to_srgb = mat3x3<f32>(
        vec3<f32>(1.6605, -0.1246, -0.0182),
        vec3<f32>(-0.5876, 1.1329, -0.1006),
        vec3<f32>(-0.0728, -0.0083, 1.1187));
    let inset = mat3x3<f32>(
        vec3<f32>(0.856627153315983, 0.137318972929847, 0.11189821299995),
        vec3<f32>(0.0951212405381588, 0.761241990602591, 0.0767994186031903),
        vec3<f32>(0.0482516061458583, 0.101439036467562, 0.811302368396859));
    let outset = mat3x3<f32>(
        vec3<f32>(1.1271005818144368, -0.1413297634984383, -0.14132976349843826),
        vec3<f32>(-0.11060664309660323, 1.157823702216272, -0.11060664309660294),
        vec3<f32>(-0.016493938717834573, -0.016493938717834257, 1.2519364065950405));
    let min_ev = -12.47393;
    let max_ev = 4.026069;
    var c = srgb_to_2020 * c_in;
    c = inset * c;
    c = max(c, vec3<f32>(1e-10));
    c = log2(c);
    c = (c - min_ev) / (max_ev - min_ev);
    c = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    c = agx_contrast(c);
    c = outset * c;
    c = pow(max(vec3<f32>(0.0), c), vec3<f32>(2.2));
    c = rec2020_to_srgb * c;
    return clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
}

fn neutral(c_in: vec3<f32>) -> vec3<f32> {
    let start_compression = 0.8 - 0.04;
    let desaturation = 0.15;
    var c = c_in;
    let x = min(c.r, min(c.g, c.b));
    var offset = 0.04;
    if (x < 0.08) {
        offset = x - 6.25 * x * x;
    }
    c = c - offset;
    let peak = max(c.r, max(c.g, c.b));
    if (peak < start_compression) {
        return c;
    }
    let d = 1.0 - start_compression;
    let new_peak = 1.0 - d * d / (peak + d - start_compression);
    c = c * (new_peak / peak);
    let g = 1.0 - 1.0 / (desaturation * (peak - new_peak) + 1.0);
    return mix(c, vec3<f32>(new_peak), g);
}

fn linear_to_srgb(c: vec3<f32>) -> vec3<f32> {
    let lo = c * 12.92;
    let hi = pow(c, vec3<f32>(0.41666)) * 1.055 - vec3<f32>(0.055);
    return select(hi, lo, c <= vec3<f32>(0.0031308));
}

fn under_shader_layer(px: vec2<i32>, scene: vec4<f32>) -> vec4<f32> {
    if (pu.has_bg == 0u) {
        return scene;
    }
    let bg = textureLoad(bg_tex, px, 0);
    // The shader pass alpha-blends over transparent black, so `bg` is already premultiplied.
    return vec4<f32>(scene.rgb + bg.rgb * (1.0 - scene.a), scene.a + bg.a * (1.0 - scene.a));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let src = textureLoad(hdr_tex, vec2<i32>(in.clip_pos.xy), 0);
    // Bloom is light added on top (premultiplied), so it also shows over the transparent desktop.
    let uv = in.clip_pos.xy / vec2<f32>(textureDimensions(hdr_tex));
    let glow = textureSampleLevel(bloom_tex, bloom_samp, uv, 0.0).rgb * pu.bloom_strength;
    let premul = src.rgb + glow;
    let a = saturate(src.a + max(glow.r, max(glow.g, glow.b)));
    if (a <= 0.0) {
        return under_shader_layer(vec2<i32>(in.clip_pos.xy), vec4<f32>(0.0));
    }
    var c = max(premul / a, vec3<f32>(0.0)) * pu.exposure;
    switch (pu.mode) {
        case 1u: { c = neutral(c); }
        case 2u: { c = aces_filmic(c); }
        case 3u: { c = agx(c); }
        case 4u: { c = saturate(c / (vec3<f32>(1.0) + c)); }
        default: {}
    }
    c = linear_to_srgb(saturate(c));
    return under_shader_layer(vec2<i32>(in.clip_pos.xy), vec4<f32>(c * a, a));
}
