use std::f32::consts::PI;
use std::mem::ManuallyDrop;
use std::path::{Component, Path};

use lightitup_protocol::{
    CanvasOp, FontWeightSpec, GpuCheckReport, NodeKind, Rect, StyleProps, TransformSpec,
    WallpaperPalette, decode_b64,
};
use png::{BitDepth, ColorType, Encoder};
use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, HMODULE, RPC_E_CHANGED_MODE};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BEZIER_SEGMENT,
    D2D1_COLOR_F, D2D1_COMPOSITE_MODE_SOURCE_OVER, D2D1_FIGURE_BEGIN_FILLED,
    D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D1_GRADIENT_STOP,
    D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    CLSID_D2D1GaussianBlur, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_ARC_SEGMENT,
    D2D1_ARC_SIZE_LARGE, D2D1_ARC_SIZE_SMALL, D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
    D2D1_BITMAP_OPTIONS_CPU_READ, D2D1_BITMAP_OPTIONS_NONE, D2D1_BITMAP_OPTIONS_TARGET,
    D2D1_BITMAP_PROPERTIES1,
    D2D1_CAP_STYLE_FLAT, D2D1_CAP_STYLE_ROUND, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
    D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP,
    D2D1_FACTORY_TYPE_MULTI_THREADED, D2D1_GAMMA_2_2, D2D1_GAUSSIANBLUR_PROP_BORDER_MODE,
    D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION, D2D1_INTERPOLATION_MODE_LINEAR,
    D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_MAP_OPTIONS_READ, D2D1_PROPERTY_TYPE_ENUM,
    D2D1_PROPERTY_TYPE_FLOAT, D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES, D2D1_ROUNDED_RECT,
    D2D1_STROKE_STYLE_PROPERTIES1, D2D1_SWEEP_DIRECTION_CLOCKWISE, D2D1CreateFactory, ID2D1Bitmap1,
    ID2D1Brush, ID2D1Device, ID2D1DeviceContext, ID2D1Factory1, ID2D1Image, ID2D1Multithread,
    ID2D1RenderTarget, ID2D1StrokeStyle,
};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11CreateDevice, ID3D11Device,
    ID3D11Device1, ID3D11Texture2D,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_EXTRA_BOLD,
    DWRITE_FONT_WEIGHT_EXTRA_LIGHT, DWRITE_FONT_WEIGHT_LIGHT, DWRITE_FONT_WEIGHT_MEDIUM,
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_FONT_WEIGHT_THIN,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
    DWRITE_TEXT_METRICS, DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER,
    DWRITE_WORD_WRAPPING_NO_WRAP, DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat,
    IDWriteTextLayout,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Dxgi::{IDXGIAdapter, IDXGIDevice, IDXGISurface};
use windows::Win32::Graphics::Gdi::{AddFontResourceExW, FR_PRIVATE, RemoveFontResourceExW};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICBitmapSource, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use windows_core::{Interface, PCWSTR};
use windows_numerics::{Matrix3x2, Vector2};

use crate::RenderError;
use crate::color::{PaintFill, Rgba, parse_box_shadow, parse_paint};
use crate::layout::{ComputedLayout, ResolvedNode, TextMeasurer};

struct SharedD2d3dSlot {
    w: u32,
    h: u32,
    wgpu_tex: wgpu::Texture,
    wgpu_view: wgpu::TextureView,
    _d3d11_tex: ID3D11Texture2D,
    d2d_bmp: ID2D1Bitmap1,
}

#[derive(Default)]
struct SharedNodeSlots {
    pair: [Option<SharedD2d3dSlot>; 2],
    next: usize,
    used: u64,
}

#[derive(Default)]
struct Shared3dCache {
    slots: std::collections::HashMap<usize, SharedNodeSlots>,
    clock: u64,
    disabled: bool,
}

pub struct D2dHeadlessRenderer {
    _d3d_device: ID3D11Device,
    d2d_factory: ID2D1Factory1,
    multithread: ID2D1Multithread,
    _d2d_device: ID2D1Device,
    d2d_ctx: ID2D1DeviceContext,
    dwrite_factory: IDWriteFactory,
    wic_factory: Option<IWICImagingFactory>,
    wgpu_3d: std::sync::Mutex<Option<crate::wgpu_3d::Wgpu3dRenderer>>,
    shared_3d: std::sync::Mutex<Shared3dCache>,
    diagnostics: std::sync::Mutex<Vec<lightitup_protocol::Diagnostic>>,
    stats3d: std::sync::Mutex<Option<lightitup_protocol::Render3dStats>>,
    gpu3d_disabled: bool,
    driver_kind: String,
    adapter_name: Option<String>,
    adapter_luid: Option<(u32, i32)>,
}

pub(crate) struct MultithreadGuard<'a>(&'a ID2D1Multithread);

impl Drop for MultithreadGuard<'_> {
    fn drop(&mut self) {
        // SAFETY: Paired with `Enter()` in `lock_multithread`.
        unsafe {
            self.0.Leave();
        }
    }
}

impl D2dHeadlessRenderer {
    pub fn new() -> Result<Self, RenderError> {
        // SAFETY: Initialize COM MTA on the calling thread; ignore RPC_E_CHANGED_MODE if already STA.
        unsafe {
            let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
            if hr.is_err() && hr != RPC_E_CHANGED_MODE {
                hr.ok()?;
            }
        }

        let (d3d_device, driver_kind) = create_d3d11_device()?;
        let dxgi_device: IDXGIDevice = d3d_device.cast()?;
        let adapter_desc = unsafe {
            dxgi_device
                .GetAdapter()
                .ok()
                .and_then(|a: IDXGIAdapter| a.GetDesc().ok())
        };
        let adapter_luid = adapter_desc
            .as_ref()
            .map(|desc| (desc.AdapterLuid.LowPart, desc.AdapterLuid.HighPart));
        let adapter_name = adapter_desc.map(|desc| {
            let len = desc
                .Description
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(desc.Description.len());
            String::from_utf16_lossy(&desc.Description[..len])
        });

        // SAFETY: Multi-threaded Direct2D factory & device creation over valid DXGI device.
        let d2d_factory: ID2D1Factory1 =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_MULTI_THREADED, None)? };
        let multithread: ID2D1Multithread = d2d_factory.cast()?;
        let d2d_device: ID2D1Device = unsafe { d2d_factory.CreateDevice(&dxgi_device)? };
        let d2d_ctx: ID2D1DeviceContext =
            unsafe { d2d_device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)? };
        let dwrite_factory: IDWriteFactory =
            unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? };
        let wic_factory: Option<IWICImagingFactory> =
            unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok() };

        Ok(Self {
            _d3d_device: d3d_device,
            d2d_factory,
            multithread,
            _d2d_device: d2d_device,
            d2d_ctx,
            dwrite_factory,
            wic_factory,
            wgpu_3d: std::sync::Mutex::new(None),
            shared_3d: std::sync::Mutex::new(Shared3dCache::default()),
            diagnostics: std::sync::Mutex::new(Vec::new()),
            stats3d: std::sync::Mutex::new(None),
            gpu3d_disabled: false,
            driver_kind,
            adapter_name,
            adapter_luid,
        })
    }

    fn push_gpu_unavailable(&self, why: String) {
        if let Ok(mut d) = self.diagnostics.lock() {
            d.push(
                lightitup_protocol::Diagnostic::error("gpu_unavailable", format!("3D rendering is unavailable: {why}"))
                    .with_hint("check `lightitup doctor` (gpu3d); the rest of the widget still renders"),
            );
        }
    }

    fn render_3d_node_shared(
        &self,
        node_idx: usize,
        scene: &lightitup_protocol::Scene3dSpec,
        w: u32,
        h: u32,
    ) -> Result<Option<ID2D1Bitmap1>, RenderError> {
        if self.gpu3d_disabled {
            self.push_gpu_unavailable("disabled".into());
            return Ok(None);
        }
        let mut wgpu_slot = self
            .wgpu_3d
            .lock()
            .map_err(|_| RenderError::Message("wgpu_3d mutex poisoned".into()))?;
        let mut shared = self
            .shared_3d
            .lock()
            .map_err(|_| RenderError::Message("shared_3d mutex poisoned".into()))?;
        if shared.disabled {
            return Ok(None);
        }
        if wgpu_slot.is_none() {
            match crate::wgpu_3d::Wgpu3dRenderer::new_with_luid(self.adapter_luid) {
                Ok(r) => *wgpu_slot = Some(r),
                Err(e) => {
                    self.push_gpu_unavailable(e.to_string());
                    return Ok(None);
                }
            }
        }
        let w3d = wgpu_slot.as_mut().expect("3d renderer");

        shared.clock += 1;
        let tick = shared.clock;
        if !shared.slots.contains_key(&node_idx) && shared.slots.len() >= 32
            && let Some(old) = shared.slots.iter().min_by_key(|(_, v)| v.used).map(|(k, _)| *k)
        {
            shared.slots.remove(&old);
        }
        let node_slots = shared.slots.entry(node_idx).or_default();
        node_slots.used = tick;
        let slot_i = node_slots.next & 1;
        node_slots.next ^= 1;

        let needs_create = node_slots.pair[slot_i]
            .as_ref()
            .is_none_or(|s| s.w != w || s.h != h);
        if needs_create {
            let create_res = (|| -> Result<SharedD2d3dSlot, RenderError> {
                let (wgpu_tex, wgpu_view, handle) = w3d.create_shared_dx12_target(w, h)?;
                let open_res = (|| -> Result<(ID3D11Texture2D, ID2D1Bitmap1), RenderError> {
                    let d3d11_1: ID3D11Device1 = self._d3d_device.cast()?;
                    let d3d11_tex: ID3D11Texture2D = unsafe { d3d11_1.OpenSharedResource1(handle)? };
                    let dxgi_surface: IDXGISurface = d3d11_tex.cast()?;
                    let props = D2D1_BITMAP_PROPERTIES1 {
                        pixelFormat: D2D1_PIXEL_FORMAT {
                            format: DXGI_FORMAT_B8G8R8A8_UNORM,
                            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                        },
                        dpiX: 96.0,
                        dpiY: 96.0,
                        bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
                        colorContext: ManuallyDrop::new(None),
                    };
                    let d2d_bmp = unsafe {
                        self.d2d_ctx
                            .CreateBitmapFromDxgiSurface(&dxgi_surface, Some(&props))?
                    };
                    Ok((d3d11_tex, d2d_bmp))
                })();
                // SAFETY: Close NT handle immediately after OpenSharedResource1 completes or fails.
                unsafe {
                    let _ = CloseHandle(handle);
                }
                let (d3d11_tex, d2d_bmp) = open_res?;
                Ok(SharedD2d3dSlot {
                    w,
                    h,
                    wgpu_tex,
                    wgpu_view,
                    _d3d11_tex: d3d11_tex,
                    d2d_bmp,
                })
            })();
            match create_res {
                Ok(entry) => node_slots.pair[slot_i] = Some(entry),
                Err(_) => {
                    shared.disabled = true;
                    shared.slots.clear();
                    return Ok(None);
                }
            }
        }
        let entry = node_slots.pair[slot_i].as_ref().expect("shared slot initialized");
        match w3d.render_scene_into_shared(scene, w, h, &entry.wgpu_tex, &entry.wgpu_view) {
            Ok((diags, stats)) => {
                self.record_stats3d(stats);
                if let Ok(mut d) = self.diagnostics.lock() {
                    d.extend(diags);
                }
                Ok(Some(entry.d2d_bmp.clone()))
            }
            Err(e) => {
                *wgpu_slot = None;
                shared.slots.clear();
                self.push_gpu_unavailable(e.to_string());
                Ok(None)
            }
        }
    }

    /// Renders one `Canvas3d` scene. A missing/lost GPU becomes a `gpu_unavailable` diagnostic and
    /// `None` (the node draws nothing) so the rest of the 2D widget still renders.
    fn render_3d_node(&self, scene: &lightitup_protocol::Scene3dSpec, w: u32, h: u32) -> Result<Option<Vec<u8>>, RenderError> {
        if self.gpu3d_disabled {
            self.push_gpu_unavailable("disabled".into());
            return Ok(None);
        }
        let mut slot = self.wgpu_3d.lock().map_err(|_| RenderError::Message("wgpu_3d mutex poisoned".into()))?;
        if slot.is_none() {
            match crate::wgpu_3d::Wgpu3dRenderer::new_with_luid(self.adapter_luid) {
                Ok(r) => *slot = Some(r),
                Err(e) => {
                    self.push_gpu_unavailable(e.to_string());
                    return Ok(None);
                }
            }
        }
        match slot.as_mut().expect("3d renderer").render_scene(scene, w, h) {
            Ok(out) => {
                self.record_stats3d(out.stats);
                if let Ok(mut d) = self.diagnostics.lock() {
                    d.extend(out.diagnostics);
                }
                Ok(Some(out.bgra))
            }
            Err(e) => {
                // Device lost or similar: drop the renderer so the next frame recreates it.
                *slot = None;
                self.push_gpu_unavailable(e.to_string());
                Ok(None)
            }
        }
    }

    /// A renderer whose 3D path always reports `gpu_unavailable` (tests only).
    #[cfg(test)]
    pub fn unavailable_for_test() -> Self {
        let mut r = Self::new().expect("renderer");
        r.gpu3d_disabled = true;
        r
    }

    /// Drains diagnostics produced by 3D rendering since the last call.
    pub fn take_diagnostics(&self) -> Vec<lightitup_protocol::Diagnostic> {
        self.diagnostics.lock().map(|mut d| std::mem::take(&mut *d)).unwrap_or_default()
    }

    /// Drains accumulated 3D render stats since the last call (`None` if no 3D node rendered).
    pub fn take_stats3d(&self) -> Option<lightitup_protocol::Render3dStats> {
        self.stats3d.lock().ok().and_then(|mut s| s.take())
    }

    fn record_stats3d(&self, s: lightitup_protocol::Render3dStats) {
        if let Ok(mut slot) = self.stats3d.lock() {
            let acc = slot.get_or_insert_with(Default::default);
            acc.triangles += s.triangles;
            acc.draw_calls += s.draw_calls;
            acc.render3d_ms += s.render3d_ms;
        }
    }

    pub fn probe_gpu() -> GpuCheckReport {
        match Self::new() {
            Ok(r) => GpuCheckReport {
                ready: true,
                driver_kind: r.driver_kind,
                adapter_name: r.adapter_name,
                d2d_ready: true,
                dwrite_ready: true,
                error: None,
            },
            Err(err) => GpuCheckReport {
                ready: false,
                driver_kind: "unavailable".into(),
                adapter_name: None,
                d2d_ready: false,
                dwrite_ready: false,
                error: Some(err.to_string()),
            },
        }
    }

    pub(crate) fn d2d_device(&self) -> &ID2D1Device {
        &self._d2d_device
    }

    pub(crate) fn lock_multithread(&self) -> MultithreadGuard<'_> {
        // SAFETY: Released deterministically on guard drop.
        unsafe {
            self.multithread.Enter();
        }
        MultithreadGuard(&self.multithread)
    }

    /// Checks the underlying D3D11/DXGI device status for `DXGI_ERROR_DEVICE_REMOVED`/`RESET`.
    pub fn check_device_status(&self) -> Result<(), RenderError> {
        unsafe { self._d3d_device.GetDeviceRemovedReason().map_err(RenderError::Windows) }
    }

    /// Allocates a GPU-resident premultiplied BGRA `ID2D1Bitmap1` target on the shared `ID2D1Device`.
    pub(crate) fn create_gpu_bitmap(
        &self,
        width: u32,
        height: u32,
    ) -> Result<ID2D1Bitmap1, RenderError> {
        let pixel_format = D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        };
        let target_props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: pixel_format,
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
            colorContext: ManuallyDrop::new(None),
        };
        let size = D2D_SIZE_U {
            width: width.max(1),
            height: height.max(1),
        };
        // SAFETY: Valid D2D1DeviceContext and bitmap properties.
        Ok(unsafe { self.d2d_ctx.CreateBitmap(size, None, 0, &target_props)? })
    }

    /// Paints `layout` into an existing GPU `ID2D1Bitmap1` without allocating a new GPU texture.
    #[cfg(test)]
    pub(crate) fn paint_into_gpu_bitmap(
        &self,
        target: &ID2D1Bitmap1,
        layout: &ComputedLayout,
    ) -> Result<(), RenderError> {
        self.paint_into_gpu_bitmap_inner(target, layout, 1.0, true)
    }

    /// Paints `layout` into an existing GPU `ID2D1Bitmap1` scaled uniformly by `scale`.
    /// Passing `scale != 1.0` renders vector shapes and DirectWrite glyphs crisply at native
    /// pixel density when widgets are user-resized on the desktop.
    pub(crate) fn paint_into_gpu_bitmap_scaled(
        &self,
        target: &ID2D1Bitmap1,
        layout: &ComputedLayout,
        scale: f32,
    ) -> Result<(), RenderError> {
        self.paint_into_gpu_bitmap_inner(target, layout, scale, true)
    }

    fn paint_into_gpu_bitmap_inner(
        &self,
        target: &ID2D1Bitmap1,
        layout: &ComputedLayout,
        scale: f32,
        allow_zero_copy: bool,
    ) -> Result<(), RenderError> {
        let scale = if scale.is_finite() && scale > 0.01 {
            scale
        } else {
            1.0
        };
        let xform = windows_numerics::Matrix3x2 {
            M11: scale,
            M12: 0.0,
            M21: 0.0,
            M22: scale,
            M31: 0.0,
            M32: 0.0,
        };
        let identity = windows_numerics::Matrix3x2::identity();
        // SAFETY: Caller holds `lock_multithread` or executes exclusively on the owning device context.
        unsafe {
            self.d2d_ctx.SetTarget(target);
            self.d2d_ctx.BeginDraw();
            self.d2d_ctx.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }));
            self.d2d_ctx.SetTransform(&xform);
        }

        let paint_res = self.paint_node(layout, layout.root_idx, 1.0, scale, allow_zero_copy);
        unsafe {
            self.d2d_ctx.SetTransform(&identity);
        }
        let end_res = unsafe { self.d2d_ctx.EndDraw(None, None) };
        unsafe {
            self.d2d_ctx.SetTarget(None);
        }
        paint_res?;
        end_res?;
        if allow_zero_copy && let Ok(ctx) = unsafe { self._d3d_device.GetImmediateContext() } {
            unsafe { ctx.Flush() };
        }
        Ok(())
    }

    /// Renders `layout` into a newly allocated GPU-resident premultiplied BGRA `ID2D1Bitmap1`.
    pub(crate) fn render_to_gpu_bitmap(
        &self,
        layout: &ComputedLayout,
    ) -> Result<(ID2D1Bitmap1, u32, u32), RenderError> {
        let width = layout.width.ceil().max(1.0) as u32;
        let height = layout.height.ceil().max(1.0) as u32;
        let target = self.create_gpu_bitmap(width, height)?;
        self.paint_into_gpu_bitmap_inner(&target, layout, 1.0, false)?;
        Ok((target, width, height))
    }

    pub fn render_to_png(&self, layout: &ComputedLayout) -> Result<Vec<u8>, RenderError> {
        let _guard = self.lock_multithread();
        let (target, width, height) = self.render_to_gpu_bitmap(layout)?;
        self.encode_target_bitmap_to_png(&target, width, height)
    }

    /// Renders `layout` composited on top of the cropped real Windows desktop wallpaper slice
    /// corresponding to `widget_rect` within `monitor_bounds`, with optional Direct2D Gaussian
    /// blur for frosted widgets.
    pub fn render_to_png_over_wallpaper(
        &self,
        layout: &ComputedLayout,
        wallpaper_path: &str,
        widget_rect: &Rect,
        monitor_bounds: &Rect,
        dim_backdrop: bool,
    ) -> Result<Vec<u8>, RenderError> {
        let _guard = self.lock_multithread();
        let width = layout.width.ceil().max(1.0) as u32;
        let height = layout.height.ceil().max(1.0) as u32;
        let target = self.create_gpu_bitmap(width, height)?;
        let crop_bmp = self.render_cropped_wallpaper_bitmap(
            wallpaper_path,
            widget_rect,
            monitor_bounds,
            width,
            height,
        );

        unsafe {
            self.d2d_ctx.SetTarget(&target);
            self.d2d_ctx.BeginDraw();
            self.d2d_ctx.Clear(Some(&D2D1_COLOR_F {
                r: 0.08,
                g: 0.08,
                b: 0.1,
                a: 1.0,
            }));

            if let Some(crop) = crop_bmp {
                let dst_rect = D2D_RECT_F {
                    left: 0.0,
                    top: 0.0,
                    right: width as f32,
                    bottom: height as f32,
                };
                let mut blur_drawn = false;
                if dim_backdrop
                    && let Ok(effect) = self.d2d_ctx.CreateEffect(&CLSID_D2D1GaussianBlur)
                {
                    let img: ID2D1Image = crop.cast()?;
                    effect.SetInput(0, Some(&img), false);
                    let _ = effect.SetValue(
                        D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32,
                        D2D1_PROPERTY_TYPE_FLOAT,
                        &14.0f32.to_le_bytes(),
                    );
                    let _ = effect.SetValue(
                        D2D1_GAUSSIANBLUR_PROP_BORDER_MODE.0 as u32,
                        D2D1_PROPERTY_TYPE_ENUM,
                        &1u32.to_le_bytes(),
                    );
                    if let Ok(out_img) = effect.cast::<ID2D1Image>() {
                        self.d2d_ctx.DrawImage(
                            &out_img,
                            None,
                            Some(&dst_rect),
                            D2D1_INTERPOLATION_MODE_LINEAR,
                            D2D1_COMPOSITE_MODE_SOURCE_OVER,
                        );
                        blur_drawn = true;
                    }
                }
                if !blur_drawn {
                    self.d2d_ctx.DrawBitmap(
                        &crop,
                        Some(&dst_rect),
                        1.0,
                        D2D1_INTERPOLATION_MODE_LINEAR,
                        None,
                        None,
                    );
                }
            }

            if dim_backdrop {
                if let Ok(veil) = self.d2d_ctx.CreateSolidColorBrush(
                    &D2D1_COLOR_F {
                        r: 0.05,
                        g: 0.06,
                        b: 0.08,
                        a: 0.22,
                    },
                    None,
                ) {
                    self.d2d_ctx.FillRectangle(
                        &D2D_RECT_F {
                            left: 0.0,
                            top: 0.0,
                            right: width as f32,
                            bottom: height as f32,
                        },
                        &veil,
                    );
                }
            }
        }

        let paint_res = self.paint_node(layout, layout.root_idx, 1.0, 1.0, false);
        let end_res = unsafe { self.d2d_ctx.EndDraw(None, None) };
        unsafe {
            self.d2d_ctx.SetTarget(None);
        }
        paint_res?;
        end_res?;

        self.encode_target_bitmap_to_png(&target, width, height)
    }

    fn render_cropped_wallpaper_bitmap(
        &self,
        wallpaper_path: &str,
        widget_rect: &Rect,
        monitor_bounds: &Rect,
        out_w: u32,
        out_h: u32,
    ) -> Option<ID2D1Bitmap1> {
        let wic = self.wic_factory.as_ref()?;
        let wp_bmp = self.load_wic_bitmap(wic, wallpaper_path).ok()?;
        let crop_bmp = self.create_gpu_bitmap(out_w.max(1), out_h.max(1)).ok()?;
        unsafe {
            let wp_sz = wp_bmp.GetSize();
            let mon_w = monitor_bounds.width.max(1) as f32;
            let mon_h = monitor_bounds.height.max(1) as f32;
            let wp_w = wp_sz.width.max(1.0);
            let wp_h = wp_sz.height.max(1.0);
            let cover_scale = (mon_w / wp_w).max(mon_h / wp_h);
            let crop_w = mon_w / cover_scale;
            let crop_h = mon_h / cover_scale;
            let crop_x0 = (wp_w - crop_w) * 0.5;
            let crop_y0 = (wp_h - crop_h) * 0.5;

            let rel_x = (widget_rect.x - monitor_bounds.x) as f32;
            let rel_y = (widget_rect.y - monitor_bounds.y) as f32;
            let src_rect = D2D_RECT_F {
                left: (crop_x0 + rel_x / cover_scale).clamp(0.0, wp_w - 1.0),
                top: (crop_y0 + rel_y / cover_scale).clamp(0.0, wp_h - 1.0),
                right: (crop_x0 + (rel_x + widget_rect.width.max(1) as f32) / cover_scale)
                    .clamp(1.0, wp_w),
                bottom: (crop_y0 + (rel_y + widget_rect.height.max(1) as f32) / cover_scale)
                    .clamp(1.0, wp_h),
            };
            let dst_rect = D2D_RECT_F {
                left: 0.0,
                top: 0.0,
                right: out_w.max(1) as f32,
                bottom: out_h.max(1) as f32,
            };
            self.d2d_ctx.SetTarget(&crop_bmp);
            self.d2d_ctx.BeginDraw();
            self.d2d_ctx.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 1.0,
            }));
            self.d2d_ctx.DrawBitmap(
                &wp_bmp,
                Some(&dst_rect),
                1.0,
                D2D1_INTERPOLATION_MODE_LINEAR,
                Some(&src_rect),
                None,
            );
            let end_ok = self.d2d_ctx.EndDraw(None, None).is_ok();
            self.d2d_ctx.SetTarget(None);
            if end_ok {
                Some(crop_bmp)
            } else {
                None
            }
        }
    }

    /// Crops the desktop wallpaper behind `widget_rect` down to 16x16 and computes dominant color,
    /// accent color, relative luminance, and recommended WCAG-contrast text color.
    pub fn extract_wallpaper_palette(
        &self,
        wallpaper_path: &str,
        widget_rect: &Rect,
        monitor_bounds: &Rect,
    ) -> Option<WallpaperPalette> {
        let _guard = self.lock_multithread();
        let sample = self.render_cropped_wallpaper_bitmap(
            wallpaper_path,
            widget_rect,
            monitor_bounds,
            16,
            16,
        )?;
        let rgba = self.read_target_rgba(&sample, 16, 16).ok()?;
        let mut r_sum = 0.0f32;
        let mut g_sum = 0.0f32;
        let mut b_sum = 0.0f32;
        let mut lum_sum = 0.0f32;
        let mut best_acc = (122u8, 162u8, 247u8, -1.0f32);
        let n = (rgba.len() / 4).max(1) as f32;

        for px in rgba.chunks_exact(4) {
            let (r, g, b) = (px[0], px[1], px[2]);
            let rf = r as f32 / 255.0;
            let gf = g as f32 / 255.0;
            let bf = b as f32 / 255.0;
            r_sum += r as f32;
            g_sum += g as f32;
            b_sum += b as f32;
            lum_sum += wcag_luminance(rf, gf, bf);
            let max_c = rf.max(gf).max(bf);
            let min_c = rf.min(gf).min(bf);
            let sat = if max_c > 0.01 { (max_c - min_c) / max_c } else { 0.0 };
            let score = sat * (0.3 + max_c);
            if score > best_acc.3 {
                best_acc = (r, g, b, score);
            }
        }

        let avg_r = (r_sum / n).round() as u8;
        let avg_g = (g_sum / n).round() as u8;
        let avg_b = (b_sum / n).round() as u8;
        let avg_lum = (lum_sum / n * 1000.0).round() / 1000.0;
        let dark_lum = wcag_luminance(20.0 / 255.0, 20.0 / 255.0, 19.0 / 255.0);
        let white_contrast = (1.0f32 + 0.05) / (avg_lum + 0.05);
        let dark_contrast = (avg_lum + 0.05) / (dark_lum + 0.05);
        let is_dark = white_contrast >= dark_contrast;
        let (rec_hex, raw_contrast) = if is_dark {
            ("#ffffff".to_string(), white_contrast)
        } else {
            ("#141413".to_string(), dark_contrast)
        };
        let contrast = (raw_contrast * 100.0).round() / 100.0;

        Some(WallpaperPalette {
            dominant_hex: format!("#{avg_r:02x}{avg_g:02x}{avg_b:02x}"),
            accent_hex: format!("#{:02x}{:02x}{:02x}", best_acc.0, best_acc.1, best_acc.2),
            average_luminance: avg_lum,
            is_dark,
            recommended_text_hex: rec_hex,
            contrast_ratio: contrast,
        })
    }

    fn read_target_rgba(
        &self,
        target: &ID2D1Bitmap1,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, RenderError> {

        let pixel_format = D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        };
        let staging_props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: pixel_format,
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
            colorContext: ManuallyDrop::new(None),
        };

        let size = D2D_SIZE_U { width, height };
        let staging = unsafe { self.d2d_ctx.CreateBitmap(size, None, 0, &staging_props)? };

        let mut rgba = vec![0u8; (width * height * 4) as usize];
        // SAFETY: `target` is detached from render context; `staging` is CPU_READ.
        unsafe {
            staging.CopyFromBitmap(None, target, None)?;
            let mapped = staging.Map(D2D1_MAP_OPTIONS_READ)?;
            let src_ptr = mapped.bits;
            let pitch = mapped.pitch as usize;

            for y in 0..height as usize {
                let row = std::slice::from_raw_parts(src_ptr.add(y * pitch), (width as usize) * 4);
                for x in 0..width as usize {
                    let b = row[x * 4];
                    let g = row[x * 4 + 1];
                    let r = row[x * 4 + 2];
                    let a = row[x * 4 + 3];
                    let dst = (y * width as usize + x) * 4;
                    if a == 0 {
                        rgba[dst..dst + 4].copy_from_slice(&[0, 0, 0, 0]);
                    } else if a == 255 {
                        rgba[dst] = r;
                        rgba[dst + 1] = g;
                        rgba[dst + 2] = b;
                        rgba[dst + 3] = 255;
                    } else {
                        let a32 = a as u32;
                        let half = a32 / 2;
                        rgba[dst] = (((r as u32) * 255 + half) / a32).min(255) as u8;
                        rgba[dst + 1] = (((g as u32) * 255 + half) / a32).min(255) as u8;
                        rgba[dst + 2] = (((b as u32) * 255 + half) / a32).min(255) as u8;
                        rgba[dst + 3] = a;
                    }
                }
            }
            staging.Unmap()?;
        }

        Ok(rgba)
    }

    fn encode_target_bitmap_to_png(
        &self,
        target: &ID2D1Bitmap1,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, RenderError> {
        let rgba = self.read_target_rgba(target, width, height)?;
        let mut out = Vec::new();
        {
            let mut encoder = Encoder::new(&mut out, width, height);
            encoder.set_color(ColorType::Rgba);
            encoder.set_depth(BitDepth::Eight);
            let mut writer = encoder
                .write_header()
                .map_err(|e| RenderError::Png(e.to_string()))?;
            writer
                .write_image_data(&rgba)
                .map_err(|e| RenderError::Png(e.to_string()))?;
        }

        Ok(out)
    }

    fn paint_node(
        &self,
        layout: &ComputedLayout,
        idx: usize,
        parent_opacity: f32,
        scale: f32,
        allow_zero_copy: bool,
    ) -> Result<(), RenderError> {
        let n = &layout.nodes[idx];
        if n.style.display.as_deref() == Some("none") {
            return Ok(());
        }
        let opacity = (parent_opacity * n.style.opacity.unwrap_or(1.0)).clamp(0.0, 1.0);
        if opacity <= 0.001 {
            return Ok(());
        }

        let rect = D2D_RECT_F {
            left: n.x,
            top: n.y,
            right: n.x + n.width,
            bottom: n.y + n.height,
        };
        let radius = n
            .style
            .border_radius
            .unwrap_or(0.0)
            .min(n.width * 0.5)
            .min(n.height * 0.5)
            .max(0.0);

        let prev_transform = if let Some(tf) = &n.style.transform {
            let mut prev = Matrix3x2::identity();
            unsafe {
                self.d2d_ctx.GetTransform(&mut prev);
                let next = compose_node_transform(tf, n.x + n.width * 0.5, n.y + n.height * 0.5, &prev);
                self.d2d_ctx.SetTransform(&next);
            }
            Some(prev)
        } else {
            None
        };

        let draw_res = (|| -> Result<(), RenderError> {
            match n.node.kind {
            NodeKind::Box | NodeKind::Slider | NodeKind::TextInput => {
                if let Some(shadow_str) = &n.style.box_shadow
                    && let Some(shadow) = parse_box_shadow(shadow_str)
                {
                    self.draw_soft_shadow(rect, radius, shadow, opacity)?;
                }

                if let Some(bg_str) = &n.style.background
                    && let Some(fill) = parse_paint(bg_str)
                {
                    let brush = self.make_brush(&fill, rect, opacity)?;
                    let rr = D2D1_ROUNDED_RECT {
                        rect,
                        radiusX: radius,
                        radiusY: radius,
                    };
                    // SAFETY: Active BeginDraw on `d2d_ctx`.
                    unsafe {
                        self.d2d_ctx.FillRoundedRectangle(&rr, &brush);
                    }
                }

                if let Some(bw) = n.style.border_width
                    && bw > 0.0
                {
                    let bc_str = n
                        .style
                        .border_color
                        .as_deref()
                        .unwrap_or("rgba(255,255,255,0.18)");
                    if let Some(fill) = parse_paint(bc_str) {
                        let inset = bw * 0.5;
                        let brect = D2D_RECT_F {
                            left: rect.left + inset,
                            top: rect.top + inset,
                            right: (rect.right - inset).max(rect.left + inset),
                            bottom: (rect.bottom - inset).max(rect.top + inset),
                        };
                        let rr = D2D1_ROUNDED_RECT {
                            rect: brect,
                            radiusX: (radius - inset).max(0.0),
                            radiusY: (radius - inset).max(0.0),
                        };
                        let brush = self.make_brush(&fill, brect, opacity)?;
                        // SAFETY: Active BeginDraw on `d2d_ctx`.
                        unsafe {
                            self.d2d_ctx.DrawRoundedRectangle(&rr, &brush, bw, None);
                        }
                    }
                }

                let clip = n.style.overflow.as_deref() == Some("hidden");
                let clip_radius = n
                    .style
                    .border_radius
                    .unwrap_or(0.0)
                    .max(0.0)
                    .min((n.width.min(n.height)) * 0.5);
                let mut pushed_rounded_layer = false;
                if clip {
                    if clip_radius > 0.5 {
                        use windows::Win32::Graphics::Direct2D::{
                            D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_LAYER_OPTIONS1_NONE,
                            D2D1_LAYER_PARAMETERS1, D2D1_ROUNDED_RECT, ID2D1Geometry,
                        };
                        let rounded = D2D1_ROUNDED_RECT {
                            rect,
                            radiusX: clip_radius,
                            radiusY: clip_radius,
                        };
                        if let Ok(rrect_geom) =
                            unsafe { self.d2d_factory.CreateRoundedRectangleGeometry(&rounded) }
                            && let Ok(geom) = rrect_geom.cast::<ID2D1Geometry>()
                        {
                            let mut layer_params = D2D1_LAYER_PARAMETERS1 {
                                contentBounds: rect,
                                geometricMask: std::mem::ManuallyDrop::new(Some(geom)),
                                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                                maskTransform: windows_numerics::Matrix3x2::identity(),
                                opacity: 1.0,
                                opacityBrush: std::mem::ManuallyDrop::new(None),
                                layerOptions: D2D1_LAYER_OPTIONS1_NONE,
                            };
                            unsafe {
                                self.d2d_ctx.PushLayer(&layer_params, None);
                                std::mem::ManuallyDrop::drop(&mut layer_params.geometricMask);
                            }
                            pushed_rounded_layer = true;
                        } else {
                            unsafe {
                                self.d2d_ctx
                                    .PushAxisAlignedClip(&rect, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                            }
                        }
                    } else {
                        unsafe {
                            self.d2d_ctx
                                .PushAxisAlignedClip(&rect, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                        }
                    }
                }

                let mut res = Ok(());
                for &child_idx in &n.children {
                    if let Err(e) = self.paint_node(layout, child_idx, opacity, scale, allow_zero_copy) {
                        res = Err(e);
                        break;
                    }
                }

                if clip {
                    unsafe {
                        if pushed_rounded_layer {
                            self.d2d_ctx.PopLayer();
                        } else {
                            self.d2d_ctx.PopAxisAlignedClip();
                        }
                    }
                }
                res?;

                if n.node.kind == NodeKind::Slider && n.width > 8.0 && n.height > 4.0 {
                    let min_v = n.node.min.unwrap_or(0.0);
                    let max_v = n.node.max.unwrap_or(100.0);
                    let val = n.node.value.unwrap_or(min_v);
                    let ratio = if max_v > min_v {
                        ((val - min_v) / (max_v - min_v)).clamp(0.0, 1.0) as f32
                    } else {
                        0.0
                    };
                    let track_h = 5.0f32.min(n.height * 0.4).max(2.0);
                    let pad = 6.0f32.min(n.width * 0.15);
                    let track_w = (n.width - pad * 2.0).max(4.0);
                    let track_y = n.y + (n.height - track_h) * 0.5;
                    let track_rect = D2D_RECT_F {
                        left: n.x + pad,
                        top: track_y,
                        right: n.x + pad + track_w,
                        bottom: track_y + track_h,
                    };
                    let track_paint = parse_paint("rgba(255,255,255,0.16)").unwrap();
                    let track_brush = self.make_brush(&track_paint, track_rect, opacity)?;
                    unsafe {
                        self.d2d_ctx.FillRoundedRectangle(
                            &D2D1_ROUNDED_RECT {
                                rect: track_rect,
                                radiusX: track_h * 0.5,
                                radiusY: track_h * 0.5,
                            },
                            &track_brush,
                        );
                    }
                    let fill_w = (track_w * ratio).max(0.0);
                    if fill_w > 0.5 {
                        let fill_rect = D2D_RECT_F {
                            right: track_rect.left + fill_w,
                            ..track_rect
                        };
                        let accent = n.style.color.as_deref().unwrap_or("#ff5a36");
                        let fill_paint =
                            parse_paint(accent).unwrap_or(PaintFill::Solid(Rgba::WHITE));
                        let fill_brush = self.make_brush(&fill_paint, fill_rect, opacity)?;
                        unsafe {
                            self.d2d_ctx.FillRoundedRectangle(
                                &D2D1_ROUNDED_RECT {
                                    rect: fill_rect,
                                    radiusX: track_h * 0.5,
                                    radiusY: track_h * 0.5,
                                },
                                &fill_brush,
                            );
                        }
                    }
                    let knob_r = (n.height * 0.34).clamp(4.0, 8.0);
                    let knob_cx = track_rect.left + fill_w;
                    let knob_cy = n.y + n.height * 0.5;
                    let knob_brush = self.make_brush(&PaintFill::Solid(Rgba::WHITE), rect, opacity)?;
                    unsafe {
                        self.d2d_ctx.FillEllipse(
                            &D2D1_ELLIPSE {
                                point: Vector2 {
                                    X: knob_cx,
                                    Y: knob_cy,
                                },
                                radiusX: knob_r,
                                radiusY: knob_r,
                            },
                            &knob_brush,
                        );
                    }
                } else if n.node.kind == NodeKind::TextInput && n.width > 8.0 && n.height > 8.0 {
                    let val = n.node.text.as_deref().unwrap_or("");
                    let (display, color_str) = if !val.is_empty() {
                        (val, n.style.color.as_deref().unwrap_or("#ffffff"))
                    } else {
                        (
                            n.node.placeholder.as_deref().unwrap_or(""),
                            "rgba(255,255,255,0.45)",
                        )
                    };
                    if !display.is_empty() {
                        let tl = self.create_text_layout(
                            display,
                            &n.style,
                            (n.width - 16.0).max(4.0),
                            (n.height - 6.0).max(4.0),
                        )?;
                        let fill = parse_paint(color_str).unwrap_or(PaintFill::Solid(Rgba::WHITE));
                        let brush = self.make_brush(&fill, rect, opacity)?;
                        let ty = n.y + (n.height - n.style.font_size.unwrap_or(14.0) * 1.25) * 0.5;
                        unsafe {
                            self.d2d_ctx.DrawTextLayout(
                                Vector2 {
                                    X: n.x + 8.0,
                                    Y: ty.max(n.y + 2.0),
                                },
                                &tl,
                                &brush,
                                D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
                            );
                        }
                    }
                }
            }
            NodeKind::Text => {
                let text = n.node.text.as_deref().unwrap_or("");
                if !text.is_empty() && n.width > 0.0 && n.height > 0.0 {
                    let text_layout =
                        self.create_text_layout(text, &n.style, n.width.max(1.0), n.height.max(1.0))?;
                    if let Some(ts_str) = &n.style.text_shadow
                        && let Some(shadow) = parse_box_shadow(ts_str)
                    {
                        let base_x = n.x + shadow.offset_x;
                        let base_y = n.y + shadow.offset_y;
                        let blur = shadow.blur.clamp(0.0, 12.0);
                        if blur > 0.5 {
                            let spread = (blur * 0.35).clamp(0.6, 3.2);
                            let halo_alpha = (shadow.color.a * opacity * 0.32).clamp(0.0, 1.0);
                            let halo_brush = unsafe {
                                self.d2d_ctx.CreateSolidColorBrush(
                                    &D2D1_COLOR_F {
                                        r: shadow.color.r,
                                        g: shadow.color.g,
                                        b: shadow.color.b,
                                        a: halo_alpha,
                                    },
                                    None,
                                )?
                            };
                            for (dx, dy) in [
                                (-spread, 0.0),
                                (spread, 0.0),
                                (0.0, -spread),
                                (0.0, spread),
                                (-spread * 0.7, -spread * 0.7),
                                (spread * 0.7, spread * 0.7),
                            ] {
                                unsafe {
                                    self.d2d_ctx.DrawTextLayout(
                                        Vector2 {
                                            X: base_x + dx,
                                            Y: base_y + dy,
                                        },
                                        &text_layout,
                                        &halo_brush,
                                        D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
                                    );
                                }
                            }
                        }
                        let core_alpha = (shadow.color.a * opacity * 0.72).clamp(0.0, 1.0);
                        let shadow_brush = unsafe {
                            self.d2d_ctx.CreateSolidColorBrush(
                                &D2D1_COLOR_F {
                                    r: shadow.color.r,
                                    g: shadow.color.g,
                                    b: shadow.color.b,
                                    a: core_alpha,
                                },
                                None,
                            )?
                        };
                        unsafe {
                            self.d2d_ctx.DrawTextLayout(
                                Vector2 {
                                    X: base_x,
                                    Y: base_y,
                                },
                                &text_layout,
                                &shadow_brush,
                                D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
                            );
                        }
                    }
                    let color_str = n.style.color.as_deref().unwrap_or("#ffffff");
                    let fill = parse_paint(color_str).unwrap_or(PaintFill::Solid(Rgba::WHITE));
                    let brush = self.make_brush(&fill, rect, opacity)?;
                    // SAFETY: Active BeginDraw on `d2d_ctx`.
                    unsafe {
                        self.d2d_ctx.DrawTextLayout(
                            Vector2 { X: n.x, Y: n.y },
                            &text_layout,
                            &brush,
                            D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
                        );
                    }
                }
            }
            NodeKind::Canvas => {
                self.paint_canvas(n, rect, opacity)?;
            }
            NodeKind::Svg => {
                if let Some(d_str) = &n.node.svg {
                    let fill_paint = n
                        .style
                        .background
                        .as_deref()
                        .or(n.style.color.as_deref())
                        .and_then(parse_paint);
                    let filled = fill_paint.is_some();
                    if let Some(geom) =
                        crate::svg_path::build_d2d_svg_geometry(&self.d2d_factory, d_str, rect, filled)?
                    {
                        if let Some(paint) = fill_paint {
                            let brush = self.make_brush(&paint, rect, opacity)?;
                            unsafe {
                                self.d2d_ctx.FillGeometry(&geom, &brush, None);
                            }
                        }
                        if let Some(bc_str) = &n.style.border_color
                            && let Some(stroke_paint) = parse_paint(bc_str)
                        {
                            let bw = n.style.border_width.unwrap_or(1.5).max(0.5);
                            let brush = self.make_brush(&stroke_paint, rect, opacity)?;
                            unsafe {
                                self.d2d_ctx.DrawGeometry(&geom, &brush, bw, None);
                            }
                        }
                    }
                }
            }
            NodeKind::Image => {
                let mut painted = false;
                if let (Some(src), Some(wic)) = (n.node.image.as_deref(), &self.wic_factory) {
                    if let Ok(bmp) = self.load_wic_bitmap(wic, src) {
                        unsafe {
                            if radius > 0.5 {
                                let geom = self.d2d_factory.CreateRoundedRectangleGeometry(
                                    &D2D1_ROUNDED_RECT {
                                        rect,
                                        radiusX: radius,
                                        radiusY: radius,
                                    },
                                )?;
                                let layer = self.d2d_ctx.CreateLayer(None)?;
                                let mut params = windows::Win32::Graphics::Direct2D::D2D1_LAYER_PARAMETERS1 {
                                    contentBounds: rect,
                                    geometricMask: ManuallyDrop::new(Some(geom.cast()?)),
                                    maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                                    maskTransform: windows_numerics::Matrix3x2::identity(),
                                    opacity: 1.0,
                                    opacityBrush: ManuallyDrop::new(None),
                                    layerOptions: windows::Win32::Graphics::Direct2D::D2D1_LAYER_OPTIONS1_NONE,
                                };
                                self.d2d_ctx.PushLayer(&params, &layer);
                                self.d2d_ctx.DrawBitmap(
                                    &bmp,
                                    Some(&rect),
                                    opacity,
                                    D2D1_INTERPOLATION_MODE_LINEAR,
                                    None,
                                    None,
                                );
                                self.d2d_ctx.PopLayer();
                                ManuallyDrop::drop(&mut params.geometricMask);
                            } else {
                                self.d2d_ctx.DrawBitmap(
                                    &bmp,
                                    Some(&rect),
                                    opacity,
                                    D2D1_INTERPOLATION_MODE_LINEAR,
                                    None,
                                    None,
                                );
                            }
                        }
                        painted = true;
                    }
                }
                if !painted
                    && let Some(bg_str) = &n.style.background
                    && let Some(fill) = parse_paint(bg_str)
                {
                    let brush = self.make_brush(&fill, rect, opacity)?;
                    let rr = D2D1_ROUNDED_RECT {
                        rect,
                        radiusX: radius,
                        radiusY: radius,
                    };
                    unsafe {
                        self.d2d_ctx.FillRoundedRectangle(&rr, &brush);
                    }
                }
            }
            NodeKind::Canvas3d => {
                if let Some(scene) = &n.node.scene3d
                    && n.width >= 1.0
                    && n.height >= 1.0
                {
                    let w_px = (n.width * scale).ceil().clamp(1.0, 4096.0) as u32;
                    let h_px = (n.height * scale).ceil().clamp(1.0, 4096.0) as u32;
                    let create_cpu_bmp = |bgra: &[u8]| -> Result<ID2D1Bitmap1, RenderError> {
                        let props = D2D1_BITMAP_PROPERTIES1 {
                            pixelFormat: D2D1_PIXEL_FORMAT {
                                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                            },
                            dpiX: 96.0,
                            dpiY: 96.0,
                            bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
                            colorContext: ManuallyDrop::new(None),
                        };
                        let size = D2D_SIZE_U {
                            width: w_px,
                            height: h_px,
                        };
                        // SAFETY: `bgra` contains `w_px * h_px * 4` valid premultiplied BGRA bytes.
                        Ok(unsafe {
                            self.d2d_ctx.CreateBitmap(
                                size,
                                Some(bgra.as_ptr() as *const _),
                                w_px * 4,
                                &props,
                            )?
                        })
                    };
                    let bmp_opt = if allow_zero_copy {
                        if let Some(shared_bmp) = self.render_3d_node_shared(idx, scene, w_px, h_px)? {
                            Some(shared_bmp)
                        } else if let Some(bgra) = self.render_3d_node(scene, w_px, h_px)? {
                            Some(create_cpu_bmp(&bgra)?)
                        } else {
                            None
                        }
                    } else if let Some(bgra) = self.render_3d_node(scene, w_px, h_px)? {
                        Some(create_cpu_bmp(&bgra)?)
                    } else {
                        None
                    };
                    if let Some(bmp) = bmp_opt {
                        unsafe {
                            if radius > 0.5 {
                                let geom = self.d2d_factory.CreateRoundedRectangleGeometry(
                                    &D2D1_ROUNDED_RECT {
                                        rect,
                                        radiusX: radius,
                                        radiusY: radius,
                                    },
                                )?;
                                let layer = self.d2d_ctx.CreateLayer(None)?;
                                let mut params =
                                    windows::Win32::Graphics::Direct2D::D2D1_LAYER_PARAMETERS1 {
                                        contentBounds: rect,
                                        geometricMask: ManuallyDrop::new(Some(geom.cast()?)),
                                        maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                                        maskTransform: windows_numerics::Matrix3x2::identity(),
                                        opacity: 1.0,
                                        opacityBrush: ManuallyDrop::new(None),
                                        layerOptions:
                                            windows::Win32::Graphics::Direct2D::D2D1_LAYER_OPTIONS1_NONE,
                                    };
                                self.d2d_ctx.PushLayer(&params, &layer);
                                self.d2d_ctx.DrawBitmap(
                                    &bmp,
                                    Some(&rect),
                                    opacity,
                                    D2D1_INTERPOLATION_MODE_LINEAR,
                                    None,
                                    None,
                                );
                                self.d2d_ctx.PopLayer();
                                ManuallyDrop::drop(&mut params.geometricMask);
                            } else {
                                self.d2d_ctx.DrawBitmap(
                                    &bmp,
                                    Some(&rect),
                                    opacity,
                                    D2D1_INTERPOLATION_MODE_LINEAR,
                                    None,
                                    None,
                                );
                            }
                        }
                    }
                }
            }
        }
            Ok(())
        })();

        if let Some(prev) = prev_transform {
            unsafe {
                self.d2d_ctx.SetTransform(&prev);
            }
        }
        draw_res?;
        Ok(())
    }

    fn draw_soft_shadow(
        &self,
        rect: D2D_RECT_F,
        radius: f32,
        shadow: crate::color::ShadowSpec,
        opacity: f32,
    ) -> Result<(), RenderError> {
        let steps = 4usize;
        let max_spread = (shadow.blur * 0.45).max(1.0);
        for i in (0..steps).rev() {
            let t = (i + 1) as f32 / steps as f32;
            let expand = max_spread * t;
            let step_alpha = (shadow.color.a * opacity) * (1.0 - t * 0.72) / (steps as f32 * 0.75);
            let srect = D2D_RECT_F {
                left: rect.left + shadow.offset_x - expand,
                top: rect.top + shadow.offset_y - expand,
                right: rect.right + shadow.offset_x + expand,
                bottom: rect.bottom + shadow.offset_y + expand,
            };
            let rr = D2D1_ROUNDED_RECT {
                rect: srect,
                radiusX: radius + expand * 0.6,
                radiusY: radius + expand * 0.6,
            };
            let brush = unsafe {
                self.d2d_ctx.CreateSolidColorBrush(
                    &D2D1_COLOR_F {
                        r: shadow.color.r,
                        g: shadow.color.g,
                        b: shadow.color.b,
                        a: step_alpha.clamp(0.0, 1.0),
                    },
                    None,
                )?
            };
            unsafe {
                self.d2d_ctx.FillRoundedRectangle(&rr, &brush);
            }
        }
        Ok(())
    }

    fn paint_canvas(
        &self,
        node: &ResolvedNode,
        bounds: D2D_RECT_F,
        opacity: f32,
    ) -> Result<(), RenderError> {
        let ox = node.x;
        let oy = node.y;

        for op in &node.node.canvas_ops {
            match op {
                CanvasOp::Rect {
                    x,
                    y,
                    w,
                    h,
                    fill,
                    stroke,
                    stroke_width,
                } => {
                    let r = D2D_RECT_F {
                        left: ox + x,
                        top: oy + y,
                        right: ox + x + w,
                        bottom: oy + y + h,
                    };
                    if let Some(f) = fill.as_deref().and_then(parse_paint) {
                        let b = self.make_brush(&f, r, opacity)?;
                        unsafe { self.d2d_ctx.FillRectangle(&r, &b) };
                    }
                    if let Some(s) = stroke.as_deref().and_then(parse_paint) {
                        let b = self.make_brush(&s, r, opacity)?;
                        unsafe { self.d2d_ctx.DrawRectangle(&r, &b, stroke_width.unwrap_or(1.5), None) };
                    }
                }
                CanvasOp::RoundRect {
                    x,
                    y,
                    w,
                    h,
                    radius,
                    fill,
                    stroke,
                    stroke_width,
                } => {
                    let r = D2D_RECT_F {
                        left: ox + x,
                        top: oy + y,
                        right: ox + x + w,
                        bottom: oy + y + h,
                    };
                    let rr = D2D1_ROUNDED_RECT {
                        rect: r,
                        radiusX: *radius,
                        radiusY: *radius,
                    };
                    if let Some(f) = fill.as_deref().and_then(parse_paint) {
                        let b = self.make_brush(&f, r, opacity)?;
                        unsafe { self.d2d_ctx.FillRoundedRectangle(&rr, &b) };
                    }
                    if let Some(s) = stroke.as_deref().and_then(parse_paint) {
                        let b = self.make_brush(&s, r, opacity)?;
                        unsafe {
                            self.d2d_ctx
                                .DrawRoundedRectangle(&rr, &b, stroke_width.unwrap_or(1.5), None)
                        };
                    }
                }
                CanvasOp::Line {
                    x1,
                    y1,
                    x2,
                    y2,
                    stroke,
                    width,
                } => {
                    if let Some(f) = parse_paint(stroke) {
                        let b = self.make_brush(&f, bounds, opacity)?;
                        unsafe {
                            self.d2d_ctx.DrawLine(
                                Vector2 {
                                    X: ox + x1,
                                    Y: oy + y1,
                                },
                                Vector2 {
                                    X: ox + x2,
                                    Y: oy + y2,
                                },
                                &b,
                                *width,
                                None,
                            );
                        }
                    }
                }
                CanvasOp::Circle {
                    cx,
                    cy,
                    r,
                    fill,
                    stroke,
                    stroke_width,
                } => {
                    let ellipse = D2D1_ELLIPSE {
                        point: Vector2 {
                            X: ox + cx,
                            Y: oy + cy,
                        },
                        radiusX: *r,
                        radiusY: *r,
                    };
                    let brect = D2D_RECT_F {
                        left: ox + cx - r,
                        top: oy + cy - r,
                        right: ox + cx + r,
                        bottom: oy + cy + r,
                    };
                    if let Some(f) = fill.as_deref().and_then(parse_paint) {
                        let b = self.make_brush(&f, brect, opacity)?;
                        unsafe { self.d2d_ctx.FillEllipse(&ellipse, &b) };
                    }
                    if let Some(s) = stroke.as_deref().and_then(parse_paint) {
                        let b = self.make_brush(&s, brect, opacity)?;
                        unsafe {
                            self.d2d_ctx
                                .DrawEllipse(&ellipse, &b, stroke_width.unwrap_or(1.5), None)
                        };
                    }
                }
                CanvasOp::Arc {
                    cx,
                    cy,
                    r,
                    start_rad,
                    end_rad,
                    stroke,
                    width,
                    cap,
                } => {
                    let Some(fill) = parse_paint(stroke) else {
                        continue;
                    };
                    let brect = D2D_RECT_F {
                        left: ox + cx - r,
                        top: oy + cy - r,
                        right: ox + cx + r,
                        bottom: oy + cy + r,
                    };
                    let brush = self.make_brush(&fill, brect, opacity)?;
                    let stroke_style = self.make_stroke_style(cap.as_deref())?;
                    let sweep = end_rad - start_rad;
                    if sweep.abs() >= 2.0 * PI - 0.001 {
                        let ellipse = D2D1_ELLIPSE {
                            point: Vector2 {
                                X: ox + cx,
                                Y: oy + cy,
                            },
                            radiusX: *r,
                            radiusY: *r,
                        };
                        unsafe {
                            self.d2d_ctx
                                .DrawEllipse(&ellipse, &brush, *width, &stroke_style);
                        }
                    } else if sweep.abs() > 0.001 {
                        let sx = ox + cx + r * start_rad.cos();
                        let sy = oy + cy + r * start_rad.sin();
                        let ex = ox + cx + r * end_rad.cos();
                        let ey = oy + cy + r * end_rad.sin();
                        let path = unsafe { self.d2d_factory.CreatePathGeometry()? };
                        let sink = unsafe { path.Open()? };
                        let arc_size = if sweep.abs() > PI {
                            D2D1_ARC_SIZE_LARGE
                        } else {
                            D2D1_ARC_SIZE_SMALL
                        };
                        unsafe {
                            sink.BeginFigure(
                                Vector2 { X: sx, Y: sy },
                                D2D1_FIGURE_BEGIN_HOLLOW,
                            );
                            sink.AddArc(&D2D1_ARC_SEGMENT {
                                point: Vector2 { X: ex, Y: ey },
                                size: D2D_SIZE_F {
                                    width: *r,
                                    height: *r,
                                },
                                rotationAngle: 0.0,
                                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                                arcSize: arc_size,
                            });
                            sink.EndFigure(D2D1_FIGURE_END_OPEN);
                            sink.Close()?;
                            self.d2d_ctx
                                .DrawGeometry(&path, &brush, *width, &stroke_style);
                        }
                    }
                }
                CanvasOp::Bars {
                    x,
                    y,
                    w,
                    h,
                    values,
                    gap,
                    radius,
                    fill,
                } => {
                    if values.is_empty() {
                        continue;
                    }
                    let Some(paint) = parse_paint(fill) else {
                        continue;
                    };
                    let n_bars = values.len() as f32;
                    let total_gap = gap * (values.len().saturating_sub(1) as f32);
                    let bar_w = ((*w - total_gap) / n_bars).max(1.0);
                    let bar_area = D2D_RECT_F {
                        left: ox + x,
                        top: oy + y,
                        right: ox + x + w,
                        bottom: oy + y + h,
                    };
                    let brush = self.make_brush(&paint, bar_area, opacity)?;
                    for (i, val) in values.iter().enumerate() {
                        let norm = val.clamp(0.0, 1.0);
                        let bh = (h * norm).max(1.0);
                        let bx = ox + x + (i as f32) * (bar_w + gap);
                        let by = oy + y + (h - bh);
                        let rr = D2D1_ROUNDED_RECT {
                            rect: D2D_RECT_F {
                                left: bx,
                                top: by,
                                right: bx + bar_w,
                                bottom: by + bh,
                            },
                            radiusX: *radius,
                            radiusY: *radius,
                        };
                        unsafe { self.d2d_ctx.FillRoundedRectangle(&rr, &brush) };
                    }
                }
                CanvasOp::Text {
                    x,
                    y,
                    text,
                    color,
                    size,
                } => {
                    let style = StyleProps {
                        font_size: Some(*size),
                        color: Some(color.clone()),
                        ..Default::default()
                    };
                    let tl = self.create_text_layout(text, &style, bounds.right - bounds.left, *size * 2.0)?;
                    let paint = parse_paint(color).unwrap_or(PaintFill::Solid(Rgba::WHITE));
                    let brush = self.make_brush(&paint, bounds, opacity)?;
                    unsafe {
                        self.d2d_ctx.DrawTextLayout(
                            Vector2 {
                                X: ox + x,
                                Y: oy + y,
                            },
                            &tl,
                            &brush,
                            D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
                        );
                    }
                }
                CanvasOp::Sparkline {
                    x,
                    y,
                    w,
                    h,
                    values,
                    stroke,
                    fill,
                    width,
                    dot,
                } => {
                    if values.len() < 2 {
                        continue;
                    }
                    let step = *w / ((values.len() - 1) as f32).max(1.0);
                    let pts: Vec<Vector2> = values
                        .iter()
                        .enumerate()
                        .map(|(i, v)| {
                            let norm = v.clamp(0.0, 1.0);
                            Vector2 {
                                X: ox + x + (i as f32) * step,
                                Y: oy + y + (1.0 - norm) * *h,
                            }
                        })
                        .collect();

                    let chart_rect = D2D_RECT_F {
                        left: ox + x,
                        top: oy + y,
                        right: ox + x + w,
                        bottom: oy + y + h,
                    };

                    if let Some(fill_str) = fill
                        && let Some(paint) = parse_paint(fill_str)
                    {
                        let brush = self.make_brush(&paint, chart_rect, opacity)?;
                        let path = unsafe { self.d2d_factory.CreatePathGeometry()? };
                        let sink = unsafe { path.Open()? };
                        unsafe {
                            sink.BeginFigure(
                                Vector2 {
                                    X: pts[0].X,
                                    Y: oy + y + h,
                                },
                                D2D1_FIGURE_BEGIN_FILLED,
                            );
                            sink.AddLine(pts[0]);
                            for i in 1..pts.len() {
                                let p0 = pts[i - 1];
                                let p1 = pts[i];
                                let mid_x = (p0.X + p1.X) * 0.5;
                                sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                                    point1: Vector2 { X: mid_x, Y: p0.Y },
                                    point2: Vector2 { X: mid_x, Y: p1.Y },
                                    point3: p1,
                                });
                            }
                            sink.AddLine(Vector2 {
                                X: pts[pts.len() - 1].X,
                                Y: oy + y + h,
                            });
                            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                            sink.Close()?;
                            self.d2d_ctx.FillGeometry(&path, &brush, None);
                        }
                    }

                    if let Some(paint) = parse_paint(stroke) {
                        let brush = self.make_brush(&paint, chart_rect, opacity)?;
                        let stroke_style = self.make_stroke_style(Some("round"))?;
                        let path = unsafe { self.d2d_factory.CreatePathGeometry()? };
                        let sink = unsafe { path.Open()? };
                        unsafe {
                            sink.BeginFigure(pts[0], D2D1_FIGURE_BEGIN_HOLLOW);
                            for i in 1..pts.len() {
                                let p0 = pts[i - 1];
                                let p1 = pts[i];
                                let mid_x = (p0.X + p1.X) * 0.5;
                                sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                                    point1: Vector2 { X: mid_x, Y: p0.Y },
                                    point2: Vector2 { X: mid_x, Y: p1.Y },
                                    point3: p1,
                                });
                            }
                            sink.EndFigure(D2D1_FIGURE_END_OPEN);
                            sink.Close()?;
                            self.d2d_ctx
                                .DrawGeometry(&path, &brush, *width, &stroke_style);
                        }
                    }

                    if let Some(dot_str) = dot
                        && let Some(paint) = parse_paint(dot_str)
                    {
                        let last = pts[pts.len() - 1];
                        let halo_brush = self.make_brush(&paint, chart_rect, opacity * 0.28)?;
                        let core_brush = self.make_brush(&paint, chart_rect, opacity)?;
                        unsafe {
                            self.d2d_ctx.FillEllipse(
                                &D2D1_ELLIPSE {
                                    point: last,
                                    radiusX: 7.0,
                                    radiusY: 7.0,
                                },
                                &halo_brush,
                            );
                            self.d2d_ctx.FillEllipse(
                                &D2D1_ELLIPSE {
                                    point: last,
                                    radiusX: 3.0,
                                    radiusY: 3.0,
                                },
                                &core_brush,
                            );
                        }
                    }
                }
                CanvasOp::RadialGlow {
                    cx,
                    cy,
                    rx,
                    ry,
                    inner,
                    outer,
                } => {
                    let Some(c_in) = crate::color::parse_color(inner) else {
                        continue;
                    };
                    let c_out = crate::color::parse_color(outer).unwrap_or(Rgba {
                        r: c_in.r,
                        g: c_in.g,
                        b: c_in.b,
                        a: 0.0,
                    });
                    let a_in = (c_in.a * opacity).clamp(0.0, 1.0);
                    let a_out = (c_out.a * opacity).clamp(0.0, 1.0);
                    let stops: Vec<D2D1_GRADIENT_STOP> = if a_out <= 0.001 {
                        // Smooth Gaussian-like volumetric falloff when fading to transparent (avoids hard outer rim).
                        vec![
                            D2D1_GRADIENT_STOP {
                                position: 0.0,
                                color: D2D1_COLOR_F { r: c_in.r, g: c_in.g, b: c_in.b, a: a_in },
                            },
                            D2D1_GRADIENT_STOP {
                                position: 0.35,
                                color: D2D1_COLOR_F { r: c_in.r, g: c_in.g, b: c_in.b, a: a_in * 0.52 },
                            },
                            D2D1_GRADIENT_STOP {
                                position: 0.72,
                                color: D2D1_COLOR_F { r: c_in.r, g: c_in.g, b: c_in.b, a: a_in * 0.14 },
                            },
                            D2D1_GRADIENT_STOP {
                                position: 1.0,
                                color: D2D1_COLOR_F { r: c_in.r, g: c_in.g, b: c_in.b, a: 0.0 },
                            },
                        ]
                    } else {
                        vec![
                            D2D1_GRADIENT_STOP {
                                position: 0.0,
                                color: D2D1_COLOR_F { r: c_in.r, g: c_in.g, b: c_in.b, a: a_in },
                            },
                            D2D1_GRADIENT_STOP {
                                position: 1.0,
                                color: D2D1_COLOR_F { r: c_out.r, g: c_out.g, b: c_out.b, a: a_out },
                            },
                        ]
                    };
                    let rt: ID2D1RenderTarget = self.d2d_ctx.cast()?;
                    let stop_col = unsafe {
                        rt.CreateGradientStopCollection(
                            &stops,
                            D2D1_GAMMA_2_2,
                            D2D1_EXTEND_MODE_CLAMP,
                        )?
                    };
                    let center = Vector2 {
                        X: ox + cx,
                        Y: oy + cy,
                    };
                    let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                        center,
                        gradientOriginOffset: Vector2 { X: 0.0, Y: 0.0 },
                        radiusX: rx.max(1.0),
                        radiusY: ry.max(1.0),
                    };
                    let brush = unsafe {
                        self.d2d_ctx
                            .CreateRadialGradientBrush(&props, None, &stop_col)?
                    };
                    unsafe {
                        self.d2d_ctx.FillEllipse(
                            &D2D1_ELLIPSE {
                                point: center,
                                radiusX: rx.max(1.0),
                                radiusY: ry.max(1.0),
                            },
                            &brush,
                        );
                    }
                }
            }
        }
        Ok(())
    }

    fn load_wic_bitmap(
        &self,
        wic: &IWICImagingFactory,
        src: &str,
    ) -> Result<ID2D1Bitmap1, RenderError> {
        let trimmed = src.trim();
        let decoder = if let Some(after) = trimmed.strip_prefix("data:") {
            let Some((_, b64)) = after.split_once(";base64,") else {
                return Err(RenderError::Message("expected base64 data URI".into()));
            };
            let bytes = decode_b64(b64).map_err(RenderError::Message)?;
            let stream = unsafe { wic.CreateStream()? };
            unsafe {
                stream.InitializeFromMemory(&bytes)?;
                wic.CreateDecoderFromStream(
                    &stream,
                    std::ptr::null(),
                    WICDecodeMetadataCacheOnDemand,
                )?
            }
        } else {
            let wide: Vec<u16> = trimmed.encode_utf16().chain(std::iter::once(0)).collect();
            unsafe {
                wic.CreateDecoderFromFilename(
                    PCWSTR(wide.as_ptr()),
                    None,
                    GENERIC_READ,
                    WICDecodeMetadataCacheOnDemand,
                )?
            }
        };

        let frame = unsafe { decoder.GetFrame(0)? };
        let converter = unsafe { wic.CreateFormatConverter()? };
        unsafe {
            converter.Initialize(
                &frame,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )?;
            let src_iface: IWICBitmapSource = converter.cast()?;
            Ok(self.d2d_ctx.CreateBitmapFromWicBitmap(&src_iface, None)?)
        }
    }

    fn make_stroke_style(&self, cap: Option<&str>) -> Result<ID2D1StrokeStyle, RenderError> {
        let cap_style = match cap {
            Some("round") => D2D1_CAP_STYLE_ROUND,
            _ => D2D1_CAP_STYLE_FLAT,
        };
        let props = D2D1_STROKE_STYLE_PROPERTIES1 {
            startCap: cap_style,
            endCap: cap_style,
            dashCap: cap_style,
            ..Default::default()
        };
        let style1 = unsafe { self.d2d_factory.CreateStrokeStyle(&props, None)? };
        Ok(style1.cast()?)
    }

    fn make_brush(
        &self,
        paint: &PaintFill,
        rect: D2D_RECT_F,
        opacity: f32,
    ) -> Result<ID2D1Brush, RenderError> {
        match paint {
            PaintFill::Solid(c) => {
                let d2d = D2D1_COLOR_F {
                    r: c.r,
                    g: c.g,
                    b: c.b,
                    a: (c.a * opacity).clamp(0.0, 1.0),
                };
                let b = unsafe { self.d2d_ctx.CreateSolidColorBrush(&d2d, None)? };
                Ok(b.cast()?)
            }
            PaintFill::LinearGradient { angle_deg, stops } => {
                let d2d_stops: Vec<D2D1_GRADIENT_STOP> = stops
                    .iter()
                    .map(|s| D2D1_GRADIENT_STOP {
                        position: s.offset,
                        color: D2D1_COLOR_F {
                            r: s.color.r,
                            g: s.color.g,
                            b: s.color.b,
                            a: (s.color.a * opacity).clamp(0.0, 1.0),
                        },
                    })
                    .collect();
                let rt: ID2D1RenderTarget = self.d2d_ctx.cast()?;
                let stop_collection = unsafe {
                    rt.CreateGradientStopCollection(
                        &d2d_stops,
                        D2D1_GAMMA_2_2,
                        D2D1_EXTEND_MODE_CLAMP,
                    )?
                };
                let cx = (rect.left + rect.right) * 0.5;
                let cy = (rect.top + rect.bottom) * 0.5;
                let hw = ((rect.right - rect.left) * 0.5).max(1.0);
                let hh = ((rect.bottom - rect.top) * 0.5).max(1.0);
                // CSS 0deg = bottom->top, 90deg = left->right, 180deg = top->bottom
                let rad = angle_deg.to_radians();
                let dx = rad.sin();
                let dy = -rad.cos();
                let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: Vector2 {
                        X: cx - dx * hw,
                        Y: cy - dy * hh,
                    },
                    endPoint: Vector2 {
                        X: cx + dx * hw,
                        Y: cy + dy * hh,
                    },
                };
                let b = unsafe {
                    self.d2d_ctx
                        .CreateLinearGradientBrush(&props, None, &stop_collection)?
                };
                Ok(b.cast()?)
            }
        }
    }

    fn create_text_layout(
        &self,
        text: &str,
        style: &StyleProps,
        max_width: f32,
        max_height: f32,
    ) -> Result<IDWriteTextLayout, RenderError> {
        build_text_layout(&self.dwrite_factory, text, style, max_width, max_height)
    }
}

/// Lightweight DirectWrite-only `TextMeasurer` requiring zero D3D11 or Direct2D device
/// allocation — used by the async daemon thread so the entire process keeps a single GPU device.
pub struct DWriteTextMeasurer {
    dwrite_factory: IDWriteFactory,
}

impl DWriteTextMeasurer {
    pub fn new() -> Result<Self, RenderError> {
        // SAFETY: Initializes shared COM MTA and a lightweight DirectWrite factory.
        unsafe {
            let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
            if hr.is_err() && hr != RPC_E_CHANGED_MODE {
                hr.ok()?;
            }
            let dwrite_factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            Ok(Self { dwrite_factory })
        }
    }
}

impl TextMeasurer for DWriteTextMeasurer {
    fn measure_text(&self, text: &str, style: &StyleProps, max_width: Option<f32>) -> (f32, f32) {
        measure_with_dwrite(&self.dwrite_factory, text, style, max_width)
    }
}

impl TextMeasurer for D2dHeadlessRenderer {
    fn measure_text(&self, text: &str, style: &StyleProps, max_width: Option<f32>) -> (f32, f32) {
        measure_with_dwrite(&self.dwrite_factory, text, style, max_width)
    }
}

fn build_text_format(
    dwrite_factory: &IDWriteFactory,
    style: &StyleProps,
) -> Result<IDWriteTextFormat, RenderError> {
    let family = style.font_family.as_deref().unwrap_or("Segoe UI");
    let family_u16: Vec<u16> = family.encode_utf16().chain(Some(0)).collect();
    let locale_u16: Vec<u16> = "en-US".encode_utf16().chain(Some(0)).collect();
    let font_size = style.font_size.unwrap_or(14.0).max(1.0);
    let weight = map_font_weight(style.font_weight.as_ref());

    let fmt = unsafe {
        dwrite_factory.CreateTextFormat(
            PCWSTR(family_u16.as_ptr()),
            None,
            weight,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            font_size,
            PCWSTR(locale_u16.as_ptr()),
        )?
    };

    let align = match style.text_align.as_deref() {
        Some("center") => DWRITE_TEXT_ALIGNMENT_CENTER,
        Some("right") => DWRITE_TEXT_ALIGNMENT_TRAILING,
        _ => DWRITE_TEXT_ALIGNMENT_LEADING,
    };
    unsafe {
        fmt.SetTextAlignment(align)?;
        if style.max_lines == Some(1) {
            fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            let ellipsis = dwrite_factory.CreateEllipsisTrimmingSign(&fmt)?;
            let trimming = DWRITE_TRIMMING {
                granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                delimiter: 0,
                delimiterCount: 0,
            };
            fmt.SetTrimming(&trimming, &ellipsis)?;
        }
    }

    Ok(fmt)
}

fn build_text_layout(
    dwrite_factory: &IDWriteFactory,
    text: &str,
    style: &StyleProps,
    max_width: f32,
    max_height: f32,
) -> Result<IDWriteTextLayout, RenderError> {
    let fmt = build_text_format(dwrite_factory, style)?;
    let text_u16: Vec<u16> = text.encode_utf16().collect();
    let layout = unsafe {
        dwrite_factory.CreateTextLayout(
            &text_u16,
            &fmt,
            max_width.max(1.0),
            max_height.max(1.0),
        )?
    };
    Ok(layout)
}

fn measure_with_dwrite(
    dwrite_factory: &IDWriteFactory,
    text: &str,
    style: &StyleProps,
    max_width: Option<f32>,
) -> (f32, f32) {
    if text.is_empty() {
        return (0.0, style.font_size.unwrap_or(14.0) * 1.2);
    }
    let max_w = max_width.unwrap_or(4096.0).max(1.0);
    if let Ok(layout) = build_text_layout(dwrite_factory, text, style, max_w, 4096.0) {
        let mut metrics = DWRITE_TEXT_METRICS::default();
        if unsafe { layout.GetMetrics(&mut metrics) }.is_ok() {
            return (
                metrics.widthIncludingTrailingWhitespace.ceil(),
                metrics.height.ceil(),
            );
        }
    }
    let fs = style.font_size.unwrap_or(14.0);
    (text.len() as f32 * fs * 0.55, fs * 1.25)
}

fn create_d3d11_device() -> Result<(ID3D11Device, String), RenderError> {
    let attempts: &[(D3D_DRIVER_TYPE, &str)] = &[
        (D3D_DRIVER_TYPE_HARDWARE, "hardware"),
        (D3D_DRIVER_TYPE_WARP, "warp"),
    ];
    let mut last_err = None;
    for &(driver, label) in attempts {
        let mut device = None;
        // SAFETY: Valid output pointer for D3D11CreateDevice.
        let res = unsafe {
            D3D11CreateDevice(
                None,
                driver,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                None,
            )
        };
        match res {
            Ok(()) => {
                if let Some(dev) = device {
                    return Ok((dev, label.to_string()));
                }
            }
            Err(e) => last_err = Some(e),
        }
    }
    Err(RenderError::Windows(last_err.unwrap()))
}

fn compose_node_transform(
    tf: &TransformSpec,
    cx: f32,
    cy: f32,
    parent: &Matrix3x2,
) -> Matrix3x2 {
    let scale = tf.scale.unwrap_or(1.0);
    let angle = tf.rotate_deg.unwrap_or(0.0).to_radians();
    let (sin, cos) = angle.sin_cos();
    let tx = tf.translate_x.unwrap_or(0.0);
    let ty = tf.translate_y.unwrap_or(0.0);

    // T(-center) * Scale * Rotate * T(+center + offset), then concatenate with `parent`.
    let m11 = scale * cos;
    let m12 = scale * sin;
    let m21 = -scale * sin;
    let m22 = scale * cos;
    let m31 = cx + tx - (cx * m11 + cy * m21);
    let m32 = cy + ty - (cx * m12 + cy * m22);

    let local = Matrix3x2 {
        M11: m11,
        M12: m12,
        M21: m21,
        M22: m22,
        M31: m31,
        M32: m32,
    };
    Matrix3x2 {
        M11: local.M11 * parent.M11 + local.M12 * parent.M21,
        M12: local.M11 * parent.M12 + local.M12 * parent.M22,
        M21: local.M21 * parent.M11 + local.M22 * parent.M21,
        M22: local.M21 * parent.M12 + local.M22 * parent.M22,
        M31: local.M31 * parent.M11 + local.M32 * parent.M21 + parent.M31,
        M32: local.M31 * parent.M12 + local.M32 * parent.M22 + parent.M32,
    }
}

/// Resolves a widget image/asset URI safely (`asset://fonts/inter.ttf` -> `<base_dir>/assets/fonts/inter.ttf`),
/// rejecting `..` or rooted traversal attempts outside the widget's `assets/` directory.
pub fn resolve_asset_uri(src: &str, base_dir: Option<&Path>) -> Result<String, String> {
    let trimmed = src.trim();
    if trimmed.starts_with("data:") {
        return Ok(trimmed.to_string());
    }
    let Some(rel) = trimmed.strip_prefix("asset://") else {
        return Err(format!("`{trimmed}` is not an asset:// or data: URI"));
    };
    // Two or more leading separators are a UNC / rooted path, not a relative
    // asset path. One leading slash is the ordinary `asset:///foo` form.
    let leading_seps = rel
        .chars()
        .take_while(|c| *c == '/' || *c == '\\')
        .count();
    if leading_seps >= 2 {
        return Err(format!(
            "unsafe rooted asset:// path rejected: `{trimmed}`"
        ));
    }
    let rel_clean = rel.trim_start_matches(['/', '\\']);
    // `asset://` and `asset:///` name the assets directory itself, not a file.
    if rel_clean.is_empty() {
        return Err(format!("asset:// URI has an empty path: `{trimmed}`"));
    }
    let rel_path = Path::new(rel_clean);
    let mut has_normal = false;
    for comp in rel_path.components() {
        match comp {
            Component::Normal(_) => has_normal = true,
            Component::CurDir => {}
            _ => {
                return Err(format!(
                    "unsafe asset:// path traversal rejected: `{trimmed}`"
                ));
            }
        }
    }
    // Dot-only paths (`asset://.`, `asset://./`, `asset:///./`) name the assets
    // directory itself, not a file.
    if !has_normal {
        return Err(format!("asset:// URI has no file component: `{trimmed}`"));
    }
    let Some(base) = base_dir else {
        return Err("asset:// URI requires a base widget directory".into());
    };
    Ok(base.join("assets").join(rel_path).to_string_lossy().into_owned())
}

/// Registers private `.ttf`/`.otf` fonts inside `<widget_dir>/assets/` for DirectWrite rendering
/// and removes them cleanly on `Drop`.
#[derive(Default)]
pub struct WidgetFontRegistration {
    paths: Vec<Vec<u16>>,
}

impl WidgetFontRegistration {
    pub fn load_from_widget_dir(widget_dir: &Path) -> Self {
        let mut reg = Self::default();
        let assets_dir = widget_dir.join("assets");
        if let Ok(entries) = std::fs::read_dir(&assets_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                let ext = path
                    .extension()
                    .and_then(|s| s.to_str())
                    .map(|s| s.to_ascii_lowercase());
                if matches!(ext.as_deref(), Some("ttf" | "otf")) {
                    let wide: Vec<u16> = path
                        .to_string_lossy()
                        .encode_utf16()
                        .chain(std::iter::once(0))
                        .collect();
                    // SAFETY: Registers private per-process font in GDI/DirectWrite until `Drop`.
                    let added = unsafe { AddFontResourceExW(PCWSTR(wide.as_ptr()), FR_PRIVATE, None) };
                    if added > 0 {
                        reg.paths.push(wide);
                    }
                }
            }
        }
        reg
    }
}

impl Drop for WidgetFontRegistration {
    fn drop(&mut self) {
        for wide in &self.paths {
            // SAFETY: Paired with successful `AddFontResourceExW(..., FR_PRIVATE, None)`.
            unsafe {
                let _ = RemoveFontResourceExW(PCWSTR(wide.as_ptr()), FR_PRIVATE.0, None);
            }
        }
    }
}

fn wcag_luminance(r: f32, g: f32, b: f32) -> f32 {
    let lin = |c: f32| {
        // IEC 61966-2-1 / wgpu_3d/textures.rs linearization breakpoint.
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
}

/// Returns `true` when `err` indicates a lost/reset DXGI or Direct2D device (`DEVICE_REMOVED`/`RESET`).
pub fn is_device_lost_error(err: &RenderError) -> bool {
    const DXGI_ERROR_DEVICE_REMOVED_HR: i32 = 0x887A0005u32 as i32;
    const DXGI_ERROR_DEVICE_RESET_HR: i32 = 0x887A0007u32 as i32;
    const D2DERR_RECREATE_TARGET_HR: i32 = 0x8899000Cu32 as i32;
    match err {
        RenderError::Windows(we) => {
            let code = we.code().0;
            code == DXGI_ERROR_DEVICE_REMOVED_HR
                || code == DXGI_ERROR_DEVICE_RESET_HR
                || code == D2DERR_RECREATE_TARGET_HR
        }
        _ => false,
    }
}

fn map_font_weight(spec: Option<&FontWeightSpec>) -> DWRITE_FONT_WEIGHT {
    match spec {
        Some(FontWeightSpec::Numeric(n)) => DWRITE_FONT_WEIGHT(*n as i32),
        Some(FontWeightSpec::Named(name)) => match name.to_ascii_lowercase().as_str() {
            "thin" | "100" => DWRITE_FONT_WEIGHT_THIN,
            "extralight" | "200" => DWRITE_FONT_WEIGHT_EXTRA_LIGHT,
            "light" | "300" => DWRITE_FONT_WEIGHT_LIGHT,
            "medium" | "500" => DWRITE_FONT_WEIGHT_MEDIUM,
            "semibold" | "600" => DWRITE_FONT_WEIGHT_SEMI_BOLD,
            "bold" | "700" => DWRITE_FONT_WEIGHT_BOLD,
            "extrabold" | "800" => DWRITE_FONT_WEIGHT_EXTRA_BOLD,
            _ => DWRITE_FONT_WEIGHT_NORMAL,
        },
        None => DWRITE_FONT_WEIGHT_NORMAL,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lightitup_protocol::{ScalarOrPx, WidgetNode};
    use std::io::Cursor;
    use std::path::PathBuf;

    #[test]
    fn renders_styled_widget_to_valid_png() {
        let renderer = D2dHeadlessRenderer::new().expect("D2D headless renderer should initialize");

        let root = WidgetNode {
            key: Some("root".into()),
            kind: NodeKind::Box,
            class_name: Some("flex flex-col p-4 rounded-2xl bg-black/70 border border-white/20".into()),
            style: StyleProps {
                width: Some(ScalarOrPx::Px(260.0)),
                height: Some(ScalarOrPx::Px(140.0)),
                gap: Some(ScalarOrPx::Px(8.0)),
                box_shadow: Some("0 6 16 rgba(0,0,0,0.4)".into()),
                ..Default::default()
            },
            children: vec![
                WidgetNode {
                    key: Some("clock".into()),
                    kind: NodeKind::Text,
                    style: StyleProps {
                        font_size: Some(36.0),
                        color: Some("linear-gradient(180deg, #ffffff 0%, #7aa2f7 100%)".into()),
                        ..Default::default()
                    },
                    text: Some("17:45".into()),
                    ..Default::default()
                },
                WidgetNode {
                    key: Some("gauge".into()),
                    kind: NodeKind::Canvas,
                    width: Some(220.0),
                    height: Some(36.0),
                    canvas_ops: vec![
                        CanvasOp::Bars {
                            x: 0.0,
                            y: 8.0,
                            w: 140.0,
                            h: 20.0,
                            values: vec![0.3, 0.7, 0.5, 0.9],
                            gap: 4.0,
                            radius: 2.0,
                            fill: "#38bdf8".into(),
                        },
                        CanvasOp::Arc {
                            cx: 185.0,
                            cy: 18.0,
                            r: 14.0,
                            start_rad: -PI * 0.5,
                            end_rad: PI * 0.75,
                            stroke: "#00f5d4".into(),
                            width: 4.0,
                            cap: Some("round".into()),
                        },
                    ],
                    ..Default::default()
                },
            ],
            ..Default::default()
        };

        let computed = crate::compute_layout(&root, 260.0, 140.0, &renderer).expect("layout");
        assert!(computed.report.clipped_nodes.is_empty());

        let png_bytes = renderer.render_to_png(&computed).expect("png encode");
        assert!(png_bytes.starts_with(b"\x89PNG\r\n\x1a\n"));

        let decoder = png::Decoder::new(Cursor::new(&png_bytes));
        let mut reader = decoder.read_info().expect("valid PNG header");
        let mut buf = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut buf).expect("valid PNG frame");
        assert_eq!(info.width, 260);
        assert_eq!(info.height, 140);

        let non_transparent_pixels = buf.chunks_exact(4).filter(|px| px[3] > 0).count();
        assert!(
            non_transparent_pixels > 500,
            "expected visible rendered pixels, found {non_transparent_pixels}"
        );
    }

    #[test]
    fn soak_test_repeated_renders_reuse_memory_cleanly() {
        let renderer = D2dHeadlessRenderer::new().expect("D2D renderer should initialize");
        let measurer = DWriteTextMeasurer::new().expect("DWrite measurer should initialize");
        let bmp = renderer.create_gpu_bitmap(240, 90).expect("GPU bitmap should allocate");

        for i in 0..100u32 {
            let root = WidgetNode {
                kind: NodeKind::Box,
                class_name: Some("p-3 rounded-xl bg-black/70".into()),
                style: StyleProps {
                    width: Some(ScalarOrPx::Px(240.0)),
                    height: Some(ScalarOrPx::Px(90.0)),
                    ..Default::default()
                },
                children: vec![WidgetNode {
                    kind: NodeKind::Text,
                    text: Some(format!("tick-{i}")),
                    style: StyleProps {
                        font_size: Some(24.0),
                        color: Some("#ffffff".into()),
                        ..Default::default()
                    },
                    ..Default::default()
                }],
                ..Default::default()
            };
            let computed = crate::compute_layout(&root, 240.0, 90.0, &measurer).expect("layout");
            let _guard = renderer.lock_multithread();
            renderer
                .paint_into_gpu_bitmap(&bmp, &computed)
                .expect("cached bitmap paint should succeed across 100 iterations");
        }
    }

    #[test]
    fn renders_svg_path_and_wic_data_uri_image_to_png() {
        let renderer = D2dHeadlessRenderer::new().expect("D2D renderer");

        // Encode a tiny 4x4 opaque vermilion PNG via `png` crate for a genuine data:image/png test.
        let mut tiny_png = Vec::new();
        {
            let mut enc = Encoder::new(&mut tiny_png, 4, 4);
            enc.set_color(ColorType::Rgba);
            enc.set_depth(BitDepth::Eight);
            let mut w = enc.write_header().unwrap();
            let px: Vec<u8> = [255u8, 90, 54, 255].repeat(16);
            w.write_image_data(&px).unwrap();
        }
        let data_uri = format!("data:image/png;base64,{}", lightitup_protocol::encode_b64(&tiny_png));

        let root = WidgetNode {
            kind: NodeKind::Box,
            style: StyleProps {
                width: Some(ScalarOrPx::Px(120.0)),
                height: Some(ScalarOrPx::Px(60.0)),
                display: Some("flex".into()),
                flex_direction: Some("row".into()),
                gap: Some(ScalarOrPx::Px(12.0)),
                ..Default::default()
            },
            children: vec![
                WidgetNode {
                    kind: NodeKind::Svg,
                    width: Some(40.0),
                    height: Some(40.0),
                    svg: Some("M 0 0 L 20 0 L 10 20 Z".into()),
                    style: StyleProps {
                        color: Some("#38bdf8".into()),
                        ..Default::default()
                    },
                    ..Default::default()
                },
                WidgetNode {
                    kind: NodeKind::Image,
                    width: Some(40.0),
                    height: Some(40.0),
                    image: Some(data_uri),
                    style: StyleProps {
                        border_radius: Some(8.0),
                        ..Default::default()
                    },
                    ..Default::default()
                },
            ],
            ..Default::default()
        };

        let computed = crate::compute_layout(&root, 120.0, 60.0, &renderer).expect("layout");
        let png_bytes = renderer.render_to_png(&computed).expect("render SVG+Image PNG");
        let decoder = png::Decoder::new(Cursor::new(&png_bytes));
        let mut reader = decoder.read_info().unwrap();
        let mut buf = vec![0; reader.output_buffer_size().unwrap()];
        reader.next_frame(&mut buf).unwrap();
        let lit = buf.chunks_exact(4).filter(|p| p[3] > 200).count();
        assert!(lit > 1000, "expected SVG + Image pixels, got {lit}");
    }

    #[test]
    fn radial_glow_respects_rgba_alpha_and_fades_smoothly() {
        let renderer = D2dHeadlessRenderer::new().expect("D2D renderer");
        let root = WidgetNode {
            kind: NodeKind::Canvas,
            width: Some(100.0),
            height: Some(100.0),
            canvas_ops: vec![CanvasOp::RadialGlow {
                cx: 50.0,
                cy: 50.0,
                rx: 40.0,
                ry: 40.0,
                inner: "rgba(255, 0, 128, 0.40)".into(),
                outer: "".into(),
            }],
            ..Default::default()
        };
        let computed = crate::compute_layout(&root, 100.0, 100.0, &renderer).expect("layout");
        let png_bytes = renderer.render_to_png(&computed).expect("render glow");
        let decoder = png::Decoder::new(Cursor::new(&png_bytes));
        let mut reader = decoder.read_info().unwrap();
        let mut buf = vec![0; reader.output_buffer_size().unwrap()];
        reader.next_frame(&mut buf).unwrap();
        let center_a = buf[(50 * 100 + 50) * 4 + 3];
        let edge_a = buf[(50 * 100 + 86) * 4 + 3];
        let outside_a = buf[(5 * 100 + 5) * 4 + 3];
        assert!(center_a >= 75 && center_a <= 130, "center alpha should be ~102, got {center_a}");
        assert!(edge_a < 25, "outer rim alpha should fade near 0, got {edge_a}");
        assert_eq!(outside_a, 0, "outside ellipse should be fully transparent");
    }

    #[test]
    fn renders_layout_over_cropped_wallpaper_png() {
        let renderer = D2dHeadlessRenderer::new().expect("D2D renderer");
        let dir = std::env::temp_dir().join("lightitup-wallpaper-crop-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let wp_path = dir.join("wall.png");

        let mut wp_png = Vec::new();
        {
            let mut enc = Encoder::new(&mut wp_png, 32, 32);
            enc.set_color(ColorType::Rgba);
            enc.set_depth(BitDepth::Eight);
            let mut w = enc.write_header().unwrap();
            let px: Vec<u8> = [24u8, 90, 210, 255].repeat(32 * 32);
            w.write_image_data(&px).unwrap();
        }
        std::fs::write(&wp_path, &wp_png).unwrap();

        let root = WidgetNode {
            kind: NodeKind::Box,
            style: StyleProps {
                width: Some(ScalarOrPx::Px(100.0)),
                height: Some(ScalarOrPx::Px(50.0)),
                ..Default::default()
            },
            ..Default::default()
        };
        let layout = crate::compute_layout(&root, 100.0, 50.0, &renderer).unwrap();
        let png_bytes = renderer
            .render_to_png_over_wallpaper(
                &layout,
                &wp_path.to_string_lossy(),
                &Rect {
                    x: 10,
                    y: 10,
                    width: 100,
                    height: 50,
                },
                &Rect {
                    x: 0,
                    y: 0,
                    width: 1920,
                    height: 1080,
                },
                false,
            )
            .expect("wallpaper crop render");
        assert!(png_bytes.starts_with(b"\x89PNG\r\n\x1a\n"));

        let dec = png::Decoder::new(Cursor::new(&png_bytes));
        let mut reader = dec.read_info().unwrap();
        let mut buf = vec![0; reader.output_buffer_size().unwrap()];
        reader.next_frame(&mut buf).unwrap();
        assert!(buf[2] > 180, "expected blue wallpaper channel sampled cleanly");

        let palette = renderer
            .extract_wallpaper_palette(
                &wp_path.to_string_lossy(),
                &Rect {
                    x: 10,
                    y: 10,
                    width: 100,
                    height: 50,
                },
                &Rect {
                    x: 0,
                    y: 0,
                    width: 1920,
                    height: 1080,
                },
            )
            .expect("palette extraction");
        assert!(palette.contrast_ratio >= 4.5, "contrast={}", palette.contrast_ratio);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn renders_native_slider_and_text_input_and_rejects_asset_traversal() {
        let base = PathBuf::from(r"C:\Widgets\demo");
        assert!(resolve_asset_uri("asset://icons/logo.png", Some(&base)).is_ok());
        assert!(resolve_asset_uri("asset://../../etc/passwd", Some(&base)).is_err());

        let renderer = D2dHeadlessRenderer::new().expect("D2D renderer");
        let root = WidgetNode {
            kind: NodeKind::Box,
            style: StyleProps {
                width: Some(ScalarOrPx::Px(220.0)),
                height: Some(ScalarOrPx::Px(90.0)),
                display: Some("flex".into()),
                flex_direction: Some("column".into()),
                gap: Some(ScalarOrPx::Px(8.0)),
                padding: Some(lightitup_protocol::SpacingSpec::Uniform(8.0)),
                ..Default::default()
            },
            children: vec![
                WidgetNode {
                    kind: NodeKind::Slider,
                    width: Some(180.0),
                    height: Some(24.0),
                    value: Some(65.0),
                    min: Some(0.0),
                    max: Some(100.0),
                    style: StyleProps {
                        color: Some("#ff5a36".into()),
                        ..Default::default()
                    },
                    ..Default::default()
                },
                WidgetNode {
                    kind: NodeKind::TextInput,
                    width: Some(180.0),
                    height: Some(32.0),
                    placeholder: Some("Filter tasks...".into()),
                    style: StyleProps {
                        background: Some("rgba(255,255,255,0.08)".into()),
                        border_width: Some(1.0),
                        border_radius: Some(6.0),
                        ..Default::default()
                    },
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let layout = crate::compute_layout(&root, 220.0, 90.0, &renderer).unwrap();
        let png = renderer.render_to_png(&layout).expect("slider+input png");
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
    }

    #[test]
    fn renders_canvas3d_node_to_png_through_d2d() {
        let renderer = D2dHeadlessRenderer::new().expect("D2D renderer");
        let root = WidgetNode {
            kind: NodeKind::Canvas3d,
            width: Some(128.0),
            height: Some(128.0),
            style: StyleProps {
                border_radius: Some(14.0),
                ..Default::default()
            },
            scene3d: Some(lightitup_protocol::Scene3dSpec {
                lights: vec![lightitup_protocol::Light3dSpec { intensity: 3.0, ..Default::default() }],
                meshes: vec![lightitup_protocol::Mesh3dSpec {
                    primitive: "icosphere".into(),
                    color: "#7aa2f7".into(),
                    metalness: 0.6,
                    roughness: 0.3,
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let layout = crate::compute_layout(&root, 128.0, 128.0, &renderer).unwrap();
        let png = renderer.render_to_png(&layout).expect("canvas3d png");
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
        let dec = png::Decoder::new(Cursor::new(&png));
        let mut reader = dec.read_info().unwrap();
        let mut buf = vec![0; reader.output_buffer_size().unwrap()];
        reader.next_frame(&mut buf).unwrap();
        let lit = buf.chunks_exact(4).filter(|p| p[3] > 200).count();
        assert!(lit > 400, "expected 3D icosphere pixels in D2D PNG, got {lit}");
        let stats = renderer.take_stats3d().expect("3d stats recorded");
        assert!(stats.draw_calls >= 1 && stats.render3d_ms > 0.0, "{stats:?}");
        assert!(renderer.take_stats3d().is_none(), "take_stats3d drains");
        let d = renderer.take_diagnostics();
        assert!(d.iter().all(|d| d.code == "frame_blown_out"), "{d:?}");
    }

    #[test]
    fn renders_scaled_canvas3d_via_gpu_bitmap() {
        let renderer = D2dHeadlessRenderer::new().expect("D2D renderer");
        let root = WidgetNode {
            kind: NodeKind::Canvas3d,
            width: Some(128.0),
            height: Some(128.0),
            scene3d: Some(lightitup_protocol::Scene3dSpec {
                lights: vec![lightitup_protocol::Light3dSpec { intensity: 3.0, ..Default::default() }],
                meshes: vec![lightitup_protocol::Mesh3dSpec {
                    primitive: "sphere".into(),
                    color: "#7aa2f7".into(),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let layout = crate::compute_layout(&root, 128.0, 128.0, &renderer).unwrap();
        let bmp = renderer.create_gpu_bitmap(256, 256).expect("2x gpu bitmap");
        renderer
            .paint_into_gpu_bitmap_scaled(&bmp, &layout, 2.0)
            .expect("2x scaled paint with zero-copy 3D");
        let png = renderer.encode_target_bitmap_to_png(&bmp, 256, 256).expect("png");
        let dec = png::Decoder::new(Cursor::new(&png));
        let mut reader = dec.read_info().unwrap();
        let mut buf = vec![0; reader.output_buffer_size().unwrap()];
        reader.next_frame(&mut buf).unwrap();
        let lit = buf.chunks_exact(4).filter(|p| p[3] > 200).count();
        assert!(lit > 1600, "expected 2x native-res 3D pixels, got {lit}");
    }

    fn canvas3d_with_text(w: f32, h: f32) -> WidgetNode {
        WidgetNode {
            kind: NodeKind::Box,
            style: StyleProps { width: Some(ScalarOrPx::Px(120.0)), height: Some(ScalarOrPx::Px(60.0)), ..Default::default() },
            children: vec![
                WidgetNode {
                    kind: NodeKind::Text,
                    text: Some("HELLO".into()),
                    style: StyleProps { color: Some("#ffffff".into()), font_size: Some(24.0), ..Default::default() },
                    ..Default::default()
                },
                WidgetNode {
                    kind: NodeKind::Canvas3d,
                    width: Some(w),
                    height: Some(h),
                    scene3d: Some(lightitup_protocol::Scene3dSpec { meshes: vec![Default::default()], ..Default::default() }),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }
    }

    #[test]
    fn zero_size_canvas_renders_nothing_without_panic() {
        let renderer = D2dHeadlessRenderer::new().expect("renderer");
        let layout = crate::compute_layout(&canvas3d_with_text(0.0, 0.0), 120.0, 60.0, &renderer).unwrap();
        assert!(renderer.render_to_png(&layout).is_ok());
    }

    #[test]
    fn canvas3d_without_gpu_still_renders_2d_text() {
        let renderer = D2dHeadlessRenderer::unavailable_for_test();
        let layout = crate::compute_layout(&canvas3d_with_text(40.0, 40.0), 120.0, 60.0, &renderer).unwrap();
        let png = renderer.render_to_png(&layout).expect("2D still renders");
        let dec = png::Decoder::new(Cursor::new(&png));
        let mut reader = dec.read_info().unwrap();
        let mut buf = vec![0; reader.output_buffer_size().unwrap()];
        reader.next_frame(&mut buf).unwrap();
        assert!(buf.chunks_exact(4).filter(|p| p[3] > 200).count() > 20, "text pixels present");
        let d = renderer.take_diagnostics();
        assert!(d.iter().any(|d| d.code == "gpu_unavailable"), "{d:?}");
    }

    #[test]
    fn renders_rounded_overflow_hidden_clip_and_scaled_gpu_bitmap() {
        let renderer = D2dHeadlessRenderer::new().expect("renderer");
        let root = WidgetNode {
            kind: NodeKind::Box,
            style: StyleProps {
                width: Some(ScalarOrPx::Px(80.0)),
                height: Some(ScalarOrPx::Px(80.0)),
                border_radius: Some(32.0),
                overflow: Some("hidden".into()),
                ..Default::default()
            },
            children: vec![WidgetNode {
                kind: NodeKind::Box,
                style: StyleProps {
                    width: Some(ScalarOrPx::Px(80.0)),
                    height: Some(ScalarOrPx::Px(80.0)),
                    background: Some("#ff4400".into()),
                    ..Default::default()
                },
                ..Default::default()
            }],
            ..Default::default()
        };
        let layout = crate::compute_layout(&root, 80.0, 80.0, &renderer).unwrap();
        let png = renderer.render_to_png(&layout).expect("rounded clip png");
        let dec = png::Decoder::new(Cursor::new(&png));
        let mut reader = dec.read_info().unwrap();
        let mut buf = vec![0; reader.output_buffer_size().unwrap()];
        reader.next_frame(&mut buf).unwrap();
        // Corner pixel (0, 0) must be transparent because the child is clipped to the rounded box.
        assert_eq!(buf[3], 0, "expected corner (0,0) clipped by rounded overflow");
        // Center pixel (40, 40) must remain opaque.
        let center_idx = (40 * 80 + 40) * 4;
        assert!(buf[center_idx + 3] > 240, "expected center pixel opaque");

        // Scaled GPU bitmap paint check.
        let bmp = renderer.create_gpu_bitmap(160, 160).expect("gpu bitmap");
        renderer
            .paint_into_gpu_bitmap_scaled(&bmp, &layout, 2.0)
            .expect("scaled paint");
    }

    #[test]
    fn resolve_asset_uri_confines_to_assets_dir() {
        let base = PathBuf::from(r"C:\Widgets\demo");
        assert!(resolve_asset_uri("asset://icons/logo.png", Some(&base)).is_ok());
        assert!(resolve_asset_uri("asset:///icons/logo.png", Some(&base)).is_ok());

        for bad in [
            "asset://",
            "asset:///",
            "asset:////",
            "asset://.",
            "asset://./",
            "asset:///./",
            "asset://../secret",
            "asset://../../etc/passwd",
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
        assert_eq!(
            resolve_asset_uri("data:image/png;base64,AAAA", None).unwrap(),
            "data:image/png;base64,AAAA"
        );
    }

    #[test]
    fn wcag_luminance_is_bounded_monotone_and_uses_04045_threshold() {
        for c in [0.0f32, 0.02, 0.039, 0.0404, 0.04045, 0.04046, 0.5, 1.0] {
            let l = wcag_luminance(c, c, c);
            assert!((0.0..=1.0).contains(&l), "{c} -> {l}");
        }
        assert!(wcag_luminance(0.0, 0.0, 0.0).abs() < 1e-7);
        assert!((wcag_luminance(1.0, 1.0, 1.0) - 1.0).abs() < 1e-6);

        // Monotone in each channel.
        let mut prev = -1.0f32;
        for i in 0..=100 {
            let c = i as f32 / 100.0;
            let l = wcag_luminance(c, 0.2, 0.3);
            assert!(l >= prev - 1e-6, "r non-monotone at {c}: {l} < {prev}");
            prev = l;
        }
        let mut prev = -1.0f32;
        for i in 0..=100 {
            let c = i as f32 / 100.0;
            let l = wcag_luminance(0.2, c, 0.3);
            assert!(l >= prev - 1e-6, "g non-monotone at {c}: {l} < {prev}");
            prev = l;
        }
        let mut prev = -1.0f32;
        for i in 0..=100 {
            let c = i as f32 / 100.0;
            let l = wcag_luminance(0.2, 0.3, c);
            assert!(l >= prev - 1e-6, "b non-monotone at {c}: {l} < {prev}");
            prev = l;
        }

        // The breakpoint is IEC 61966-2-1's 0.04045, not the old 0.03928.
        let c = 0.04f32;
        let linear = c / 12.92;
        let srgb = ((c + 0.055) / 1.055).powf(2.4);
        assert!(
            (wcag_luminance(c, c, c) - linear).abs() < 1e-6,
            "0.04 must use the linear branch"
        );
        assert!(srgb < linear, "sanity: the two branches differ here");
    }
}
