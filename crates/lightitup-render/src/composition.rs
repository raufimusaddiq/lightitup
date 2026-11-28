//! Live `Windows.UI.Composition` presentation engine sharing `D2dHeadlessRenderer`'s
//! `ID2D1Device`, with pure-Rust `IGraphicsEffectD2D1Interop` (`CLSID_D2D1GaussianBlur`)
//! for live `HostBackdropBrush` frosted glass clipped to rounded widget geometry.

use std::sync::RwLock;

use lightitup_protocol::BackdropMode;
use windows::Foundation::{IPropertyValue, PropertyValue, Size};
use windows::Graphics::DirectX::{DirectXAlphaMode, DirectXPixelFormat};
use windows::Graphics::Effects::{
    IGraphicsEffect, IGraphicsEffect_Impl, IGraphicsEffectSource, IGraphicsEffectSource_Impl,
};
use windows::System::DispatcherQueueController;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{
    CompositionBrush, CompositionDrawingSurface, CompositionEffectSourceParameter,
    CompositionGraphicsDevice, CompositionRoundedRectangleGeometry, CompositionStretch, Compositor,
    ContainerVisual, SpriteVisual,
};
use windows::Win32::Foundation::{HWND, POINT, RPC_E_CHANGED_MODE, SIZE};
use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F, D2D1_COLOR_F};
use windows::Win32::Graphics::Direct2D::{
    CLSID_D2D1GaussianBlur, D2D1_GAUSSIANBLUR_OPTIMIZATION_BALANCED,
    D2D1_GAUSSIANBLUR_PROP_BORDER_MODE, D2D1_GAUSSIANBLUR_PROP_OPTIMIZATION,
    D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
    ID2D1Bitmap1, ID2D1DeviceContext,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::WinRT::Composition::{
    ICompositionDrawingSurfaceInterop, ICompositorDesktopInterop, ICompositorInterop,
};
use windows::Win32::System::WinRT::Graphics::Direct2D::{
    GRAPHICS_EFFECT_PROPERTY_MAPPING, GRAPHICS_EFFECT_PROPERTY_MAPPING_DIRECT,
    IGraphicsEffectD2D1Interop, IGraphicsEffectD2D1Interop_Impl,
};
use windows::Win32::System::WinRT::{
    CreateDispatcherQueueController, DQTAT_COM_STA, DQTYPE_THREAD_CURRENT, DispatcherQueueOptions,
};
use windows_core::{GUID, HSTRING, Interface, PCWSTR, implement};
use windows_numerics::{Matrix3x2, Vector2};

use crate::RenderError;
use crate::d2d_headless::D2dHeadlessRenderer;
use crate::layout::ComputedLayout;

/// Pure-Rust Win2D-free Direct2D GaussianBlur effect bridge for `Compositor::CreateEffectFactory`.
#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct GaussianBlurEffect {
    name: RwLock<HSTRING>,
    blur_amount: f32,
    source: IGraphicsEffectSource,
}

impl GaussianBlurEffect {
    fn new(blur_amount: f32, source_name: &str) -> Result<IGraphicsEffect, RenderError> {
        let param = CompositionEffectSourceParameter::Create(&HSTRING::from(source_name))?;
        let source: IGraphicsEffectSource = param.cast()?;
        let effect = Self {
            name: RwLock::new(HSTRING::from("LightItUpGaussianBlur")),
            blur_amount,
            source,
        };
        Ok(effect.into())
    }
}

impl IGraphicsEffectSource_Impl for GaussianBlurEffect_Impl {}

impl IGraphicsEffect_Impl for GaussianBlurEffect_Impl {
    fn Name(&self) -> windows_core::Result<HSTRING> {
        Ok(self.name.read().unwrap().clone())
    }

    fn SetName(&self, name: &HSTRING) -> windows_core::Result<()> {
        *self.name.write().unwrap() = name.clone();
        Ok(())
    }
}

impl IGraphicsEffectD2D1Interop_Impl for GaussianBlurEffect_Impl {
    fn GetEffectId(&self) -> windows_core::Result<GUID> {
        Ok(CLSID_D2D1GaussianBlur)
    }

    fn GetNamedPropertyMapping(
        &self,
        name: &PCWSTR,
        index: *mut u32,
        mapping: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING,
    ) -> windows_core::Result<()> {
        let prop = unsafe { name.to_string().unwrap_or_default() };
        let idx = match prop.as_str() {
            "BlurAmount" => D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32,
            "Optimization" => D2D1_GAUSSIANBLUR_PROP_OPTIMIZATION.0 as u32,
            "BorderMode" => D2D1_GAUSSIANBLUR_PROP_BORDER_MODE.0 as u32,
            _ => return Err(windows_core::Error::from(windows::Win32::Foundation::E_INVALIDARG)),
        };
        unsafe {
            *index = idx;
            *mapping = GRAPHICS_EFFECT_PROPERTY_MAPPING_DIRECT;
        }
        Ok(())
    }

    fn GetPropertyCount(&self) -> windows_core::Result<u32> {
        Ok(3)
    }

    fn GetProperty(&self, index: u32) -> windows_core::Result<IPropertyValue> {
        let insp = match index {
            0 => PropertyValue::CreateSingle(self.blur_amount)?,
            1 => PropertyValue::CreateUInt32(D2D1_GAUSSIANBLUR_OPTIMIZATION_BALANCED.0 as u32)?,
            // D2D1_BORDER_MODE_HARD = 1
            2 => PropertyValue::CreateUInt32(1u32)?,
            _ => return Err(windows_core::Error::from(windows::Win32::Foundation::E_INVALIDARG)),
        };
        insp.cast()
    }

    fn GetSource(&self, index: u32) -> windows_core::Result<IGraphicsEffectSource> {
        if index == 0 {
            Ok(self.source.clone())
        } else {
            Err(windows_core::Error::from(windows::Win32::Foundation::E_INVALIDARG))
        }
    }

    fn GetSourceCount(&self) -> windows_core::Result<u32> {
        Ok(1)
    }
}

/// STA UI-thread `Windows.UI.Composition` host sharing the Direct2D GPU device across all widgets.
pub struct CompositionEngine {
    _dispatcher_controller: DispatcherQueueController,
    compositor: Compositor,
    graphics_device: CompositionGraphicsDevice,
}

impl CompositionEngine {
    /// Initializes STA COM, WinRT `DispatcherQueueController`, `Compositor`, and the shared
    /// `CompositionGraphicsDevice` bound to `renderer`'s `ID2D1Device`.
    pub fn new(renderer: &D2dHeadlessRenderer) -> Result<Self, RenderError> {
        // SAFETY: Must be called on the dedicated Win32 STA UI thread.
        unsafe {
            let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            if hr.is_err() && hr != RPC_E_CHANGED_MODE {
                hr.ok()?;
            }
        }

        let options = DispatcherQueueOptions {
            dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_STA,
        };
        // SAFETY: Valid `DispatcherQueueOptions` on STA thread.
        let dispatcher_controller = unsafe { CreateDispatcherQueueController(options)? };
        let compositor = Compositor::new()?;
        let interop: ICompositorInterop = compositor.cast()?;
        // SAFETY: `renderer.d2d_device()` is a valid `ID2D1Device` sharing the same D3D11 device.
        let graphics_device = unsafe { interop.CreateGraphicsDevice(renderer.d2d_device())? };

        Ok(Self {
            _dispatcher_controller: dispatcher_controller,
            compositor,
            graphics_device,
        })
    }

    /// Creates a `WidgetCompositionSurface` attached to `hwnd`.
    pub fn create_surface(
        &self,
        hwnd: HWND,
        width: u32,
        height: u32,
        backdrop: BackdropMode,
    ) -> Result<WidgetCompositionSurface, RenderError> {
        let desktop_interop: ICompositorDesktopInterop = self.compositor.cast()?;
        // SAFETY: `hwnd` is a valid top-level widget window on the UI thread.
        let target = unsafe { desktop_interop.CreateDesktopWindowTarget(hwnd, false)? };

        let root = self.compositor.CreateContainerVisual()?;
        let size_vec = Vector2::new(width.max(1) as f32, height.max(1) as f32);
        root.SetSize(size_vec)?;
        target.SetRoot(&root)?;

        // Optional live backdrop blur visual clipped to the widget's rounded rectangle geometry.
        let backdrop_visual = self.compositor.CreateSpriteVisual()?;
        backdrop_visual.SetSize(size_vec)?;
        let clip_geom = self.compositor.CreateRoundedRectangleGeometry()?;
        clip_geom.SetSize(size_vec)?;
        clip_geom.SetCornerRadius(Vector2::new(0.0, 0.0))?;
        let geo_clip = self.compositor.CreateGeometricClipWithGeometry(&clip_geom)?;
        backdrop_visual.SetClip(&geo_clip)?;
        if let Some(brush) = self.build_backdrop_brush(backdrop) {
            let _ = backdrop_visual.SetBrush(&brush);
        }

        // Foreground Direct2D drawing surface visual.
        let drawing_surface = self.graphics_device.CreateDrawingSurface(
            Size {
                Width: width.max(1) as f32,
                Height: height.max(1) as f32,
            },
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            DirectXAlphaMode::Premultiplied,
        )?;
        let surface_brush = self
            .compositor
            .CreateSurfaceBrushWithSurface(&drawing_surface)?;
        surface_brush.SetStretch(CompositionStretch::Fill)?;
        let fg_visual = self.compositor.CreateSpriteVisual()?;
        fg_visual.SetSize(size_vec)?;
        fg_visual.SetBrush(&surface_brush)?;

        let children = root.Children()?;
        children.InsertAtTop(&backdrop_visual)?;
        children.InsertAtTop(&fg_visual)?;

        Ok(WidgetCompositionSurface {
            target,
            root,
            backdrop_visual,
            clip_geom,
            fg_visual,
            drawing_surface,
            cached_bitmap: None,
            width: width.max(1),
            height: height.max(1),
            base_width: width.max(1) as f32,
            base_corner_radius: 0.0,
            preview_dirty: false,
            backdrop,
        })
    }

    fn build_backdrop_brush(&self, mode: BackdropMode) -> Option<CompositionBrush> {
        match mode {
            BackdropMode::None => None,
            BackdropMode::Mica => self
                .compositor
                .CreateHostBackdropBrush()
                .ok()
                .and_then(|b| b.cast().ok()),
            BackdropMode::Acrylic | BackdropMode::Frosted => {
                let sigma = if mode == BackdropMode::Frosted {
                    18.0
                } else {
                    12.0
                };
                let host_brush = self.compositor.CreateHostBackdropBrush().ok()?;
                if let Ok(effect) = GaussianBlurEffect::new(sigma, "backdrop")
                    && let Ok(factory) = self.compositor.CreateEffectFactory(&effect)
                    && let Ok(effect_brush) = factory.CreateBrush()
                    && effect_brush
                        .SetSourceParameter(&HSTRING::from("backdrop"), &host_brush)
                        .is_ok()
                {
                    effect_brush.cast().ok()
                } else {
                    host_brush.cast().ok()
                }
            }
        }
    }

    /// Smoothly stretches the live Composition visuals to `(width, height)` during an interactive
    /// corner resize without reallocating the Direct2D GPU target or surface until resize completes.
    pub fn set_live_preview_size(
        &self,
        surface: &mut WidgetCompositionSurface,
        width: u32,
        height: u32,
    ) -> Result<(), RenderError> {
        let w = width.max(1) as f32;
        let h = height.max(1) as f32;
        let size_vec = Vector2::new(w, h);
        surface.root.SetSize(size_vec)?;
        surface.backdrop_visual.SetSize(size_vec)?;
        surface.clip_geom.SetSize(size_vec)?;
        surface.fg_visual.SetSize(size_vec)?;
        let scale = w / surface.base_width.max(1.0);
        let radius = (surface.base_corner_radius * scale).min((w.min(h)) * 0.5);
        surface
            .clip_geom
            .SetCornerRadius(Vector2::new(radius, radius))?;
        surface.preview_dirty = true;
        Ok(())
    }

    /// Presents `layout` onto `surface` at 1.0× scale via GPU-only Direct2D bitmap reuse.
    pub fn present(
        &self,
        surface: &mut WidgetCompositionSurface,
        renderer: &D2dHeadlessRenderer,
        layout: &ComputedLayout,
        backdrop: BackdropMode,
    ) -> Result<(), RenderError> {
        self.present_scaled(surface, renderer, layout, backdrop, 1.0)
    }

    /// Presents `layout` onto `surface` at uniform `scale` via GPU-only Direct2D bitmap reuse
    /// (zero per-frame GPU allocation churn and zero CPU readback).
    pub fn present_scaled(
        &self,
        surface: &mut WidgetCompositionSurface,
        renderer: &D2dHeadlessRenderer,
        layout: &ComputedLayout,
        backdrop: BackdropMode,
        scale: f32,
    ) -> Result<(), RenderError> {
        let scale = if scale.is_finite() && scale > 0.01 {
            scale.clamp(0.4, 2.5)
        } else {
            1.0
        };
        let _guard = renderer.lock_multithread();
        let w = (layout.width * scale).ceil().max(1.0) as u32;
        let h = (layout.height * scale).ceil().max(1.0) as u32;

        // Reuse the GPU target bitmap when widget dimensions are unchanged.
        let need_new_bitmap = match &surface.cached_bitmap {
            Some((_, bw, bh)) => *bw != w || *bh != h,
            None => true,
        };
        if need_new_bitmap {
            let bmp = renderer.create_gpu_bitmap(w, h)?;
            surface.cached_bitmap = Some((bmp, w, h));
        }
        let (bitmap, _, _) = surface
            .cached_bitmap
            .as_ref()
            .expect("cached bitmap populated above");
        renderer.paint_into_gpu_bitmap_scaled(bitmap, layout, scale)?;

        if surface.width != w || surface.height != h {
            let interop: ICompositionDrawingSurfaceInterop = surface.drawing_surface.cast()?;
            unsafe {
                interop.Resize(SIZE {
                    cx: w as i32,
                    cy: h as i32,
                })?;
            }
            surface.width = w;
            surface.height = h;
            surface.preview_dirty = true;
        }
        if surface.preview_dirty {
            let size_vec = Vector2::new(w as f32, h as f32);
            surface.root.SetSize(size_vec)?;
            surface.backdrop_visual.SetSize(size_vec)?;
            surface.clip_geom.SetSize(size_vec)?;
            surface.fg_visual.SetSize(size_vec)?;
            surface.preview_dirty = false;
        }
        surface.base_width = layout.width.max(1.0);
        surface.base_corner_radius = layout.root_corner_radius();

        if surface.backdrop != backdrop {
            surface.backdrop = backdrop;
            if let Some(brush) = self.build_backdrop_brush(backdrop) {
                let _ = surface.backdrop_visual.SetBrush(&brush);
            } else {
                let _ = surface.backdrop_visual.SetBrush(None);
            }
        }

        let radius = (layout.root_corner_radius() * scale).min((w.min(h) as f32) * 0.5);
        surface
            .clip_geom
            .SetCornerRadius(Vector2::new(radius, radius))?;

        let interop: ICompositionDrawingSurfaceInterop = surface.drawing_surface.cast()?;
        let mut offset = POINT::default();
        // SAFETY: Shared ID2D1Device renders cached GPU bitmap directly into Composition surface.
        unsafe {
            let ctx: ID2D1DeviceContext = interop.BeginDraw(None, &mut offset)?;
            ctx.SetTransform(&Matrix3x2::identity());
            ctx.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }));
            let dest = D2D_RECT_F {
                left: offset.x as f32,
                top: offset.y as f32,
                right: offset.x as f32 + w as f32,
                bottom: offset.y as f32 + h as f32,
            };
            ctx.DrawBitmap(
                bitmap,
                Some(&dest),
                1.0,
                D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                None,
                None,
            );
            interop.EndDraw()?;
        }

        Ok(())
    }
}

/// Per-widget `Windows.UI.Composition` visual tree & drawing surface with deterministic
/// server-side WinRT `Close()` teardown on drop.
pub struct WidgetCompositionSurface {
    target: DesktopWindowTarget,
    root: ContainerVisual,
    backdrop_visual: SpriteVisual,
    clip_geom: CompositionRoundedRectangleGeometry,
    fg_visual: SpriteVisual,
    drawing_surface: CompositionDrawingSurface,
    cached_bitmap: Option<(ID2D1Bitmap1, u32, u32)>,
    width: u32,
    height: u32,
    base_width: f32,
    base_corner_radius: f32,
    preview_dirty: bool,
    backdrop: BackdropMode,
}

impl Drop for WidgetCompositionSurface {
    fn drop(&mut self) {
        self.cached_bitmap = None;
        let _ = self.target.SetRoot(None);
        if let Ok(children) = self.root.Children() {
            let _ = children.RemoveAll();
        }
        let _ = self.drawing_surface.Close();
        let _ = self.fg_visual.Close();
        let _ = self.backdrop_visual.Close();
        let _ = self.clip_geom.Close();
        let _ = self.root.Close();
        let _ = self.target.Close();
    }
}
