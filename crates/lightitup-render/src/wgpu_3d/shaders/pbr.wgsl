// LightItUp physically based mesh shader.
// Lighting follows three.js r160 `MeshStandardMaterial` / `lights_physical_pars_fragment`
// (MIT, (c) three.js authors): Lambert diffuse albedo/π, GGX + Smith-correlated + Schlick specular.
// Output is linear HDR, premultiplied alpha.

const PI: f32 = 3.141592653589793;
const RECIPROCAL_PI: f32 = 0.3183098861837907;

struct GpuLight {
    pos_kind: vec4<f32>,        // xyz position, w kind (0 dir, 1 point, 2 spot, 3 hemisphere)
    dir_range: vec4<f32>,       // xyz direction light travels (toward target), w cutoff distance (0 = ∞)
    color_intensity: vec4<f32>, // linear rgb, w intensity
    spot_decay: vec4<f32>,      // x cos(angle), y cos(angle·(1−penumbra)), z decay, w shadow index (−1 none)
    ground: vec4<f32>,          // hemisphere ground color (linear)
};

struct SceneU {
    view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,      // xyz, w time (s)
    ambient: vec4<f32>,         // linear irradiance rgb
    counts: vec4<u32>,          // x light count
    fog_color: vec4<f32>,       // rgb linear, w mode (0 none, 1 linear, 2 exp²)
    fog_params: vec4<f32>,      // x density, y near, z far
    lights: array<GpuLight, 8>,
};

struct MeshU {
    model: mat4x4<f32>,
    normal_c0: vec4<f32>,
    normal_c1: vec4<f32>,
    normal_c2: vec4<f32>,
    base_color: vec4<f32>,      // linear rgb, a opacity
    emissive: vec4<f32>,        // linear rgb × intensity
    material: vec4<f32>,        // x metalness, y roughness, z normal scale, w flags
    extra: vec4<f32>,           // x alpha-mask cutoff
    params: array<vec4<f32>, 4>,
};

@group(0) @binding(0) var<uniform> scene: SceneU;
@group(1) @binding(0) var<uniform> mesh: MeshU;
@group(2) @binding(0) var mat_sampler: sampler;
@group(2) @binding(1) var map_tex: texture_2d<f32>;        // sRGB
@group(2) @binding(2) var normal_tex: texture_2d<f32>;     // linear, tangent space
@group(2) @binding(3) var roughness_tex: texture_2d<f32>;  // linear, G channel
@group(2) @binding(4) var metalness_tex: texture_2d<f32>;  // linear, B channel
@group(2) @binding(5) var emissive_tex: texture_2d<f32>;   // sRGB
@group(2) @binding(6) var ao_tex: texture_2d<f32>;         // linear, R channel

const FLAG_NORMAL_MAP: u32 = 1u;
const FLAG_RECEIVE_SHADOW: u32 = 2u;
const FLAG_ALPHA_MASK: u32 = 4u;

struct ShadowU {
    vp: array<mat4x4<f32>, 2>,
    params: array<vec4<f32>, 2>,   // x depth bias, y normal bias, z PCF radius (texels), w texel size
    count: vec4<u32>,
};
@group(3) @binding(0) var shadow_tex: texture_depth_2d_array;
@group(3) @binding(1) var shadow_cmp: sampler_comparison;
@group(3) @binding(2) var<uniform> shadow: ShadowU;

struct EnvU {
    inv_view_proj: mat4x4<f32>,
    intensity: f32,
    has_env: u32,
    background: u32,
    max_lod: f32,
};
@group(3) @binding(3) var env_specular: texture_cube<f32>;
@group(3) @binding(4) var env_irradiance: texture_cube<f32>;
@group(3) @binding(5) var brdf_lut: texture_2d<f32>;
@group(3) @binding(6) var env_sampler: sampler;
@group(3) @binding(7) var<uniform> envu: EnvU;
@group(3) @binding(8) var env_base: texture_cube<f32>;

fn shadow_factor(slot: u32, world_pos: vec3<f32>, n: vec3<f32>) -> f32 {
    let prm = shadow.params[slot];
    let clip = shadow.vp[slot] * vec4<f32>(world_pos + n * prm.y, 1.0);
    let ndc = clip.xyz / clip.w;
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, -ndc.y * 0.5 + 0.5);
    if (any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) || ndc.z > 1.0 || ndc.z < 0.0) {
        return 1.0;
    }
    var poisson = array<vec2<f32>, 16>(
        vec2<f32>(-0.94201624, -0.39906216), vec2<f32>(0.94558609, -0.76890725),
        vec2<f32>(-0.09418410, -0.92938870), vec2<f32>(0.34495938, 0.29387760),
        vec2<f32>(-0.91588581, 0.45771432), vec2<f32>(-0.81544232, -0.87912464),
        vec2<f32>(-0.38277543, 0.27676845), vec2<f32>(0.97484398, 0.75648379),
        vec2<f32>(0.44323325, -0.97511554), vec2<f32>(0.53742981, -0.47373420),
        vec2<f32>(-0.26496911, -0.41893023), vec2<f32>(0.79197514, 0.19090188),
        vec2<f32>(-0.24188840, 0.99706507), vec2<f32>(-0.81409955, 0.91437590),
        vec2<f32>(0.19984126, 0.78641367), vec2<f32>(0.14383161, -0.14100790));
    let depth = ndc.z + prm.x;
    var lit = 0.0;
    for (var i = 0; i < 16; i = i + 1) {
        lit = lit + textureSampleCompareLevel(shadow_tex, shadow_cmp, uv + poisson[i] * prm.z * prm.w, i32(slot), depth);
    }
    return lit / 16.0;
}

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) norm: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) tangent: vec4<f32>,
    // Per-instance (identity + white for non-instanced meshes).
    @location(4) i_m0: vec4<f32>,
    @location(5) i_m1: vec4<f32>,
    @location(6) i_m2: vec4<f32>,
    @location(7) i_m3: vec4<f32>,
    @location(8) i_n0: vec4<f32>,
    @location(9) i_n1: vec4<f32>,
    @location(10) i_n2: vec4<f32>,
    @location(11) i_color: vec4<f32>,
};

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) tangent: vec4<f32>,
    @location(4) inst_color: vec4<f32>,
    @location(5) local_pos: vec3<f32>,
};

@vertex
fn vs_main(in: VsIn) -> VsOut {
    let imodel = mat4x4<f32>(in.i_m0, in.i_m1, in.i_m2, in.i_m3);
    let model = mesh.model * imodel;
    let wp = model * vec4<f32>(in.pos, 1.0);
    let nmat = mat3x3<f32>(mesh.normal_c0.xyz, mesh.normal_c1.xyz, mesh.normal_c2.xyz)
        * mat3x3<f32>(in.i_n0.xyz, in.i_n1.xyz, in.i_n2.xyz);
    let mmat = mat3x3<f32>(model[0].xyz, model[1].xyz, model[2].xyz);
    var out: VsOut;
    out.clip_pos = scene.view_proj * wp;
    out.world_pos = wp.xyz;
    out.normal = normalize(nmat * in.norm);
    out.uv = in.uv;
    out.tangent = vec4<f32>(normalize(mmat * in.tangent.xyz), in.tangent.w);
    out.inst_color = in.i_color;
    out.local_pos = in.pos;
    return out;
}

struct SurfaceIn {
    world_pos: vec3<f32>,
    local_pos: vec3<f32>,
    normal: vec3<f32>,
    tangent: vec4<f32>,
    uv: vec2<f32>,
    view_dir: vec3<f32>,
    time: f32,
    params: array<vec4<f32>, 4>,
};

struct Surface {
    albedo: vec3<f32>,
    alpha: f32,
    normal: vec3<f32>,
    roughness: f32,
    metalness: f32,
    emissive: vec3<f32>,
    ao: f32,
};

fn tbn_normal(n: vec3<f32>, tangent: vec4<f32>, ts: vec3<f32>) -> vec3<f32> {
    let t = normalize(tangent.xyz - n * dot(n, tangent.xyz));
    let b = cross(n, t) * tangent.w;
    return normalize(t * ts.x + b * ts.y + n * ts.z);
}

// Standard material (factors × maps) at this pixel. Sampled once in uniform control flow in
// `fs_main`, so hooks may call `default_surface` anywhere (even inside branches).
var<private> standard_surface: Surface;
var<private> instance_color: vec3<f32>;

fn default_surface(s: SurfaceIn) -> Surface {
    return standard_surface;
}

fn sample_standard(s: SurfaceIn) -> Surface {
    var o: Surface;
    let base = textureSample(map_tex, mat_sampler, s.uv);
    o.albedo = mesh.base_color.rgb * base.rgb * instance_color;
    o.alpha = mesh.base_color.a * base.a;
    o.roughness = mesh.material.y * textureSample(roughness_tex, mat_sampler, s.uv).g;
    o.metalness = mesh.material.x * textureSample(metalness_tex, mat_sampler, s.uv).b;
    o.emissive = mesh.emissive.rgb * textureSample(emissive_tex, mat_sampler, s.uv).rgb;
    o.ao = textureSample(ao_tex, mat_sampler, s.uv).r;
    var ts = textureSample(normal_tex, mat_sampler, s.uv).xyz * 2.0 - 1.0;
    ts = vec3<f32>(ts.xy * mesh.material.z, ts.z);
    o.normal = s.normal;
    if ((u32(mesh.material.w) & FLAG_NORMAL_MAP) != 0u) {
        o.normal = tbn_normal(s.normal, s.tangent, ts);
    }
    return o;
}

//__SURFACE_HOOK__

fn brdf_lambert(diffuse_color: vec3<f32>) -> vec3<f32> {
    return RECIPROCAL_PI * diffuse_color;
}

fn f_schlick(f0: vec3<f32>, f90: f32, v_o_h: f32) -> vec3<f32> {
    let fresnel = exp2((-5.55473 * v_o_h - 6.98316) * v_o_h);
    return f0 * (1.0 - fresnel) + (f90 * fresnel);
}

fn v_ggx_smith_correlated(alpha: f32, n_o_l: f32, n_o_v: f32) -> f32 {
    let a2 = alpha * alpha;
    let gv = n_o_l * sqrt(a2 + (1.0 - a2) * n_o_v * n_o_v);
    let gl = n_o_v * sqrt(a2 + (1.0 - a2) * n_o_l * n_o_l);
    return 0.5 / max(gv + gl, 1e-6);
}

fn d_ggx(alpha: f32, n_o_h: f32) -> f32 {
    let a2 = alpha * alpha;
    let denom = n_o_h * n_o_h * (a2 - 1.0) + 1.0;
    return RECIPROCAL_PI * a2 / (denom * denom);
}

fn distance_attenuation(d: f32, cutoff: f32, decay: f32) -> f32 {
    var falloff = 1.0 / max(pow(d, decay), 0.01);
    if (cutoff > 0.0) {
        let r = saturate(1.0 - pow(d / cutoff, 4.0));
        falloff = falloff * r * r;
    }
    return falloff;
}

@fragment
fn fs_main(in: VsOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    var geo_n = normalize(in.normal);
    if (!front) {
        geo_n = -geo_n;
    }
    let v = normalize(scene.camera_pos.xyz - in.world_pos);

    var si: SurfaceIn;
    si.world_pos = in.world_pos;
    si.local_pos = in.local_pos;
    si.normal = geo_n;
    si.tangent = in.tangent;
    si.uv = in.uv;
    si.view_dir = v;
    si.time = scene.camera_pos.w;
    si.params = mesh.params;
    instance_color = in.inst_color.rgb;
    standard_surface = sample_standard(si);
    let s = surface(si);
    let masked = (u32(mesh.material.w) & FLAG_ALPHA_MASK) != 0u;
    if (masked && s.alpha < mesh.extra.x) {
        discard;
    }

    let n = normalize(s.normal);
    let metal = saturate(s.metalness);
    // Specular anti-aliasing from screen-space normal variation (three.js geometryRoughness).
    let dxy = max(abs(dpdx(geo_n)), abs(dpdy(geo_n)));
    let geometry_roughness = max(max(dxy.x, dxy.y), dxy.z);
    let roughness = min(max(s.roughness, 0.0525) + geometry_roughness, 1.0);
    let alpha_r = roughness * roughness;
    let diffuse_color = s.albedo * (1.0 - metal);
    let f0 = mix(vec3<f32>(0.04), s.albedo, metal);
    let n_o_v = saturate(dot(n, v));

    var diffuse = scene.ambient.rgb * brdf_lambert(diffuse_color) * s.ao;
    var specular = vec3<f32>(0.0);

    let count = min(scene.counts.x, 8u);
    for (var i = 0u; i < count; i = i + 1u) {
        let lt = scene.lights[i];
        let kind = u32(lt.pos_kind.w + 0.5);
        var color = lt.color_intensity.rgb * lt.color_intensity.w;
        if (kind == 3u) {
            let w = 0.5 * n.y + 0.5;
            diffuse = diffuse + mix(lt.ground.rgb, lt.color_intensity.rgb, w) * lt.color_intensity.w * brdf_lambert(diffuse_color) * s.ao;
            continue;
        }
        var l = -lt.dir_range.xyz;
        if (kind == 1u || kind == 2u) {
            let delta = lt.pos_kind.xyz - in.world_pos;
            let d = max(length(delta), 1e-4);
            l = delta / d;
            color = color * distance_attenuation(d, lt.dir_range.w, lt.spot_decay.z);
            if (kind == 2u) {
                let angle_cos = dot(l, -lt.dir_range.xyz);
                color = color * smoothstep(lt.spot_decay.x, lt.spot_decay.y, angle_cos);
            }
        }
        let n_o_l = saturate(dot(n, l));
        if (n_o_l <= 0.0) {
            continue;
        }
        let slot = lt.spot_decay.w;
        if (slot >= 0.0 && (u32(mesh.material.w) & FLAG_RECEIVE_SHADOW) != 0u && u32(slot) < shadow.count.x) {
            color = color * shadow_factor(u32(slot), in.world_pos, geo_n);
        }
        let irradiance = n_o_l * color;
        let h = normalize(l + v);
        let n_o_h = saturate(dot(n, h));
        let v_o_h = saturate(dot(v, h));
        let f = f_schlick(f0, 1.0, v_o_h);
        specular = specular + irradiance * f * v_ggx_smith_correlated(alpha_r, n_o_l, n_o_v) * d_ggx(alpha_r, n_o_h);
        diffuse = diffuse + irradiance * brdf_lambert(diffuse_color);
    }

    if (envu.has_env != 0u) {
        let r = reflect(-v, n);
        let irr = textureSampleLevel(env_irradiance, env_sampler, n, 0.0).rgb;
        let pre = textureSampleLevel(env_specular, env_sampler, r, roughness * envu.max_lod).rgb;
        let ab = textureSampleLevel(brdf_lut, env_sampler, vec2<f32>(max(n_o_v, 1e-3), roughness), 0.0).rg;
        diffuse = diffuse + diffuse_color * irr * envu.intensity * s.ao;
        specular = specular + pre * (f0 * ab.x + ab.y) * envu.intensity * s.ao;
    }

    var lit = diffuse + specular + s.emissive;
    // three.js-style fog (radial distance from the camera).
    let fog_mode = u32(scene.fog_color.w + 0.5);
    if (fog_mode != 0u) {
        let d = length(in.world_pos - scene.camera_pos.xyz);
        var f = smoothstep(scene.fog_params.y, scene.fog_params.z, d);
        if (fog_mode == 2u) {
            let x = scene.fog_params.x * d;
            f = 1.0 - exp(-x * x);
        }
        lit = mix(lit, scene.fog_color.rgb, saturate(f));
    }
    let a = select(saturate(s.alpha), 1.0, masked);
    return vec4<f32>(lit * a, a);
}

// ---- environment background (drawn first, behind everything, never fogged) ----
struct BgOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_bg(@builtin(vertex_index) vid: u32) -> BgOut {
    var p = array<vec2<f32>, 3>(vec2<f32>(-1.0, -3.0), vec2<f32>(3.0, 1.0), vec2<f32>(-1.0, 1.0));
    var out: BgOut;
    out.pos = vec4<f32>(p[vid], 0.0, 1.0);
    out.ndc = p[vid];
    return out;
}

@fragment
fn fs_bg(in: BgOut) -> @location(0) vec4<f32> {
    let far = envu.inv_view_proj * vec4<f32>(in.ndc, 1.0, 1.0);
    let dir = normalize(far.xyz / far.w - scene.camera_pos.xyz);
    return vec4<f32>(textureSampleLevel(env_base, env_sampler, dir, 0.0).rgb * envu.intensity, 1.0);
}
