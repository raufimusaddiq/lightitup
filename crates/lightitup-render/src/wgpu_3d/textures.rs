//! Texture decoding (WIC for PNG/JPG, Radiance `.hdr`) and a byte-capped LRU GPU texture cache.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use lightitup_protocol::{Diagnostic, decode_b64};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppRGBA, IWICImagingFactory, WICBitmapDitherTypeNone,
    WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};

pub(crate) const MAX_TEXTURE_DIM: u32 = 4096;
const CACHE_CAP_BYTES: u64 = 256 * 1024 * 1024;

pub(crate) struct GpuTexture {
    pub view: wgpu::TextureView,
    pub gpu_bytes: u64,
}

/// Reads a filesystem path or `data:` URI.
pub(crate) fn read_bytes(uri: &str) -> Result<Vec<u8>, String> {
    if let Some(after) = uri.trim().strip_prefix("data:") {
        let (_, b64) = after.split_once(";base64,").ok_or("data: URI must be base64 (`data:<mime>;base64,...`)")?;
        return decode_b64(b64);
    }
    std::fs::read(uri).map_err(|e| format!("cannot read `{uri}`: {e}"))
}

/// Decodes PNG/JPG/BMP/GIF/TIFF (anything WIC knows) to straight-alpha RGBA8.
pub(crate) fn decode_ldr(uri: &str) -> Result<(u32, u32, Vec<u8>), String> {
    let bytes = read_bytes(uri)?;
    decode_ldr_bytes(&bytes)
}

pub(crate) fn decode_ldr_bytes(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let wic_err = |e: windows_core::Error| format!("image decode failed: {}", e.message());
    // SAFETY: COM calls on a freshly created in-proc WIC factory; buffers sized from GetSize.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).map_err(wic_err)?;
        let stream = wic.CreateStream().map_err(wic_err)?;
        stream.InitializeFromMemory(bytes).map_err(wic_err)?;
        let decoder = wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand).map_err(wic_err)?;
        let frame = decoder.GetFrame(0).map_err(wic_err)?;
        let conv = wic.CreateFormatConverter().map_err(wic_err)?;
        conv.Initialize(&frame, &GUID_WICPixelFormat32bppRGBA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)
            .map_err(wic_err)?;
        let (mut w, mut h) = (0u32, 0u32);
        conv.GetSize(&mut w, &mut h).map_err(wic_err)?;
        if w == 0 || h == 0 {
            return Err("image has zero size".into());
        }
        if w > MAX_TEXTURE_DIM || h > MAX_TEXTURE_DIM {
            return Err(format!("too large: {w}×{h}"));
        }
        let mut px = vec![0u8; (w * h * 4) as usize];
        conv.CopyPixels(std::ptr::null(), w * 4, &mut px).map_err(wic_err)?;
        Ok((w, h, px))
    }
}

fn srgb_to_lin(b: u8) -> f32 {
    let c = b as f32 / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn lin_to_srgb(c: f32) -> u8 {
    let s = if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
    (s.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// 2×2 box-filtered mip chain (RGB averaged in linear space for sRGB textures).
fn build_mips(w: u32, h: u32, base: Vec<u8>, srgb: bool) -> Vec<(u32, u32, Vec<u8>)> {
    let lut: Vec<f32> = (0..=255u8).map(srgb_to_lin).collect();
    let mut mips = vec![(w, h, base)];
    while let Some((pw, ph, prev)) = mips.last().filter(|(pw, ph, _)| *pw > 1 || *ph > 1) {
        let (nw, nh) = ((pw / 2).max(1), (ph / 2).max(1));
        let (pw, ph) = (*pw, *ph);
        let mut out = vec![0u8; (nw * nh * 4) as usize];
        for y in 0..nh {
            for x in 0..nw {
                for c in 0..4usize {
                    let mut acc = 0.0f32;
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let sx = (x * 2 + dx).min(pw - 1);
                        let sy = (y * 2 + dy).min(ph - 1);
                        let b = prev[((sy * pw + sx) * 4) as usize + c];
                        acc += if srgb && c < 3 { lut[b as usize] } else { b as f32 / 255.0 };
                    }
                    let avg = acc * 0.25;
                    out[((y * nw + x) * 4) as usize + c] =
                        if srgb && c < 3 { lin_to_srgb(avg) } else { (avg * 255.0 + 0.5) as u8 };
                }
            }
        }
        mips.push((nw, nh, out));
    }
    mips
}

pub(crate) fn upload_rgba8(device: &wgpu::Device, queue: &wgpu::Queue, w: u32, h: u32, px: Vec<u8>, srgb: bool, label: &str) -> GpuTexture {
    let mips = build_mips(w, h, px, srgb);
    let format = if srgb { wgpu::TextureFormat::Rgba8UnormSrgb } else { wgpu::TextureFormat::Rgba8Unorm };
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: mips.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let mut bytes = 0u64;
    for (level, (mw, mh, data)) in mips.iter().enumerate() {
        bytes += data.len() as u64;
        queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &tex, mip_level: level as u32, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            data,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(mw * 4), rows_per_image: Some(*mh) },
            wgpu::Extent3d { width: *mw, height: *mh, depth_or_array_layers: 1 },
        );
    }
    GpuTexture { view: tex.create_view(&wgpu::TextureViewDescriptor::default()), gpu_bytes: bytes }
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct Key {
    uri_hash: u64,
    mtime_ns: u128,
    len: u64,
    srgb: bool,
}

fn key_for(uri: &str, srgb: bool) -> Key {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    uri.hash(&mut h);
    let meta = (!uri.starts_with("data:")).then(|| std::fs::metadata(uri).ok()).flatten();
    Key {
        uri_hash: h.finish(),
        mtime_ns: meta
            .as_ref()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .unwrap_or(0),
        len: meta.map(|m| m.len()).unwrap_or(uri.len() as u64),
        srgb,
    }
}

/// LRU cache of decoded GPU textures, capped by GPU bytes.
#[derive(Default)]
pub(crate) struct TextureCache {
    entries: HashMap<Key, (Arc<GpuTexture>, u64)>,
    clock: u64,
    bytes: u64,
}

impl TextureCache {
    pub fn get(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        uri: &str,
        srgb: bool,
        diags: &mut Vec<Diagnostic>,
        source: &str,
    ) -> Option<Arc<GpuTexture>> {
        self.clock += 1;
        let key = key_for(uri, srgb);
        if let Some((tex, used)) = self.entries.get_mut(&key) {
            *used = self.clock;
            return Some(tex.clone());
        }
        let shown = if uri.starts_with("data:") { "data: URI" } else { uri };
        let (w, h, px) = match decode_ldr(uri) {
            Ok(v) => v,
            Err(e) if e.starts_with("too large") => {
                diags.push(
                    Diagnostic::error("texture_too_large", format!("`{shown}` is {}; the limit is {MAX_TEXTURE_DIM}×{MAX_TEXTURE_DIM}", &e[10..]))
                        .with_hint("downscale the image")
                        .with_source(source),
                );
                return None;
            }
            Err(e) => {
                diags.push(
                    Diagnostic::error("asset_decode_failed", format!("`{shown}`: {e}"))
                        .with_hint("textures must be PNG or JPG (environment maps may also be .hdr)")
                        .with_source(source),
                );
                return None;
            }
        };
        let tex = Arc::new(upload_rgba8(device, queue, w, h, px, srgb, "material_tex"));
        self.bytes += tex.gpu_bytes;
        self.entries.insert(key, (tex.clone(), self.clock));
        while self.bytes > CACHE_CAP_BYTES && self.entries.len() > 1 {
            let Some(oldest) = self.entries.iter().min_by_key(|(_, (_, u))| *u).map(|(k, _)| k.clone()) else { break };
            if let Some((t, _)) = self.entries.remove(&oldest) {
                self.bytes -= t.gpu_bytes;
            }
        }
        Some(tex)
    }

}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::tests::{gpu, px};
    use super::*;
    use lightitup_protocol::{Camera3dSpec, Light3dSpec, LightKind, Mesh3dSpec, Scene3dSpec, ToneMapping};
    use std::path::PathBuf;

    pub(crate) fn write_png(name: &str, w: u32, h: u32, rgba: &[u8]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("liup-tex-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join(name);
        let f = std::fs::File::create(&p).unwrap();
        let mut enc = png::Encoder::new(std::io::BufWriter::new(f), w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().unwrap().write_image_data(rgba).unwrap();
        p
    }

    fn plane_scene(mesh: Mesh3dSpec) -> Scene3dSpec {
        Scene3dSpec {
            camera: Camera3dSpec { position: [0.0, 0.0, 1.2], fov_deg: 45.0, ..Default::default() },
            // Ambient irradiance π → Lambert diffuse returns exactly the albedo.
            ambient_intensity: std::f32::consts::PI,
            meshes: vec![Mesh3dSpec { primitive: "plane".into(), ..mesh }],
            tone_mapping: ToneMapping::None,
            ..Default::default()
        }
    }

    #[test]
    fn decodes_png_to_rgba8() {
        let p = write_png("dec.png", 2, 1, &[255, 0, 0, 255, 0, 0, 255, 128]);
        let (w, h, px) = decode_ldr(p.to_str().unwrap()).unwrap();
        assert_eq!((w, h), (2, 1));
        assert_eq!(px, vec![255, 0, 0, 255, 0, 0, 255, 128]);
    }

    #[test]
    fn checker_map_shows_two_colors() {
        let Some(mut r) = gpu() else { return };
        let p = write_png("checker.png", 2, 2, &[0, 0, 0, 255, 255, 255, 255, 255, 255, 255, 255, 255, 0, 0, 0, 255]);
        let out = r
            .render_scene(&plane_scene(Mesh3dSpec { map: Some(p.to_string_lossy().into()), ..Default::default() }), 64, 64)
            .unwrap();
        assert!(super::super::tests::noisy(&out.diagnostics).is_empty(), "{:?}", out.diagnostics);
        // Plane spans the view; quadrant centers sit on texel centers.
        let tl = px(&out.bgra, 64, 16, 16)[2];
        let tr = px(&out.bgra, 64, 47, 16)[2];
        // Bilinear filtering leaks ~3.5% of the neighbouring texel at these pixels (≈ byte 56).
        assert!(tl < 90 && tr > 200, "top-left {tl} top-right {tr}");
    }

    #[test]
    fn normal_map_changes_shading() {
        let Some(mut r) = gpu() else { return };
        let lit = |r: &mut crate::wgpu_3d::Wgpu3dRenderer, normal_map: Option<String>| {
            let mut s = plane_scene(Mesh3dSpec { normal_map, ..Default::default() });
            s.ambient_intensity = 0.0;
            s.lights = vec![Light3dSpec { kind: LightKind::Directional, position: [0.0, 0.0, 1.0], intensity: 3.0, ..Default::default() }];
            let out = r.render_scene(&s, 32, 32).unwrap();
            assert!(super::super::tests::noisy(&out.diagnostics).is_empty(), "{:?}", out.diagnostics);
            px(&out.bgra, 32, 16, 16)[2] as i32
        };
        let flat = write_png("flat_n.png", 1, 1, &[128, 128, 255, 255]);
        let tilted = write_png("tilt_n.png", 1, 1, &[255, 128, 128, 255]);
        let none = lit(&mut r, None);
        assert!((lit(&mut r, Some(flat.to_string_lossy().into())) - none).abs() <= 2);
        assert!((lit(&mut r, Some(tilted.to_string_lossy().into())) - none).abs() > 20);
    }

    #[test]
    fn corrupt_png_diagnoses_and_still_renders() {
        let Some(mut r) = gpu() else { return };
        let dir = std::env::temp_dir().join(format!("liup-tex-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("corrupt.png");
        std::fs::write(&p, b"\x89PNG\r\n\x1a\ntruncated").unwrap();
        let out = r
            .render_scene(&plane_scene(Mesh3dSpec { color: "#ff0000".into(), map: Some(p.to_string_lossy().into()), ..Default::default() }), 32, 32)
            .unwrap();
        let d = out.diagnostics.iter().find(|d| d.code == "asset_decode_failed").expect("diagnostic");
        assert_eq!(d.source.as_deref(), Some("mesh:0.map"));
        let c = px(&out.bgra, 32, 16, 16);
        assert!(c[2] > 200 && c[1] < 30, "mesh renders in base color without the map: {c:?}");
    }

    #[test]
    fn oversized_texture_rejected() {
        let Some(mut r) = gpu() else { return };
        let p = write_png("wide.png", 4097, 1, &vec![255u8; 4097 * 4]);
        let out = r.render_scene(&plane_scene(Mesh3dSpec { map: Some(p.to_string_lossy().into()), ..Default::default() }), 16, 16).unwrap();
        assert!(out.diagnostics.iter().any(|d| d.code == "texture_too_large"));
    }
}

#[cfg(test)]
mod bend_conformance {
    use super::*;

    #[test]
    fn srgb_roundtrip_is_exact_for_every_byte() {
        for b in 0..=255u8 {
            assert_eq!(lin_to_srgb(srgb_to_lin(b)), b, "byte {b}");
        }
    }

    fn chain_dims(w: u32, h: u32) -> Vec<(u32, u32)> {
        let px = vec![0u8; (w * h * 4) as usize];
        let mips = build_mips(w, h, px, false);
        mips.iter().map(|(w, h, _)| (*w, *h)).collect()
    }

    #[test]
    fn mip_chain_length_matches_floor_log2_and_ends_at_one_by_one() {
        for (w, h) in [(1, 1), (2, 1), (1, 8), (3, 3), (5, 9), (16, 2), (64, 64), (13, 7)] {
            let dims = chain_dims(w, h);
            let expected = (w.max(h) as f32).log2().floor() as usize + 1;
            assert_eq!(dims.len(), expected, "{w}x{h}: {dims:?}");
            assert_eq!(*dims.last().unwrap(), (1, 1), "{w}x{h}: {dims:?}");
            for pair in dims.windows(2) {
                assert_eq!(pair[1], ((pair[0].0 / 2).max(1), (pair[0].1 / 2).max(1)));
            }
        }
    }

    #[test]
    fn constant_image_is_constant_at_every_mip_level() {
        for srgb in [false, true] {
            for b in [0u8, 1, 37, 128, 254, 255] {
                let px = vec![b, b / 2, 255 - b, 200].repeat(8 * 8);
                let mips = build_mips(8, 8, px, srgb);
                for (level, (_, _, data)) in mips.iter().enumerate() {
                    let first = &data[0..4];
                    for texel in data.chunks_exact(4) {
                        assert_eq!(texel, first, "srgb={srgb} byte={b} level={level}");
                    }
                }
            }
        }
    }
}
