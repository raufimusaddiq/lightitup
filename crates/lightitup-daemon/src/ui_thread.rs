//! Dedicated Win32 STA + WinRT `DispatcherQueue` UI thread owning all widget `HWND`s,
//! `Windows.UI.Composition` surfaces, `DesktopLayerController` (`Win+D` helper), and System Tray.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};

use lightitup_protocol::{BackdropMode, ClickThroughMode, Rect, WindowLayer};
use lightitup_render::{
    CompositionEngine, ComputedLayout, D2dHeadlessRenderer, WidgetCompositionSurface,
    WidgetFontRegistration, is_device_lost_error,
};
use lightitup_win::{
    DesktopLayerController, HitRect, HotkeyManager, MAX_WIDGET_SCALE, MIN_WIDGET_SCALE,
    TrayIcon, WM_APP_FOREGROUND_CHANGED, WM_APP_TRAY, WidgetWindow, WindowEvent,
    init_dpi_awareness,
};
use serde_json::{Value, json};
use tokio::sync::{mpsc as tokio_mpsc, oneshot};
use tracing::{info, warn};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GWLP_USERDATA,
    GetMessageW, GetWindowLongPtrW, MSG, PostMessageW, PostQuitMessage, RegisterClassExW,
    SetWindowLongPtrW, TranslateMessage, WM_DISPLAYCHANGE, WM_HOTKEY, WM_USER, WNDCLASSEXW,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::w;

use crate::DaemonError;

const WM_APP_WAKE: u32 = WM_USER + 40;

pub enum UiCommand {
    UpsertSurface {
        id: String,
        dir: PathBuf,
        rect: Rect,
        layer: WindowLayer,
        click_through: ClickThroughMode,
        backdrop: BackdropMode,
        snap_edges: bool,
        keep_on_screen: bool,
        scale: f32,
        locked: bool,
        layout: ComputedLayout,
        reply: oneshot::Sender<Result<Rect, String>>,
    },
    PresentLayout {
        id: String,
        layout: ComputedLayout,
        backdrop: BackdropMode,
        dynamic_size: bool,
        scale: f32,
    },
    PreviewResize {
        id: String,
        width: u32,
        height: u32,
    },
    SetWidgetFlags {
        id: String,
        locked: Option<bool>,
        layer: Option<WindowLayer>,
    },
    UpdateWindow {
        id: String,
        rect: Option<Rect>,
        layer: Option<WindowLayer>,
        click_through: Option<ClickThroughMode>,
        backdrop: Option<BackdropMode>,
        reply: oneshot::Sender<Result<Rect, String>>,
    },
    SyncSiblings,
    RemoveWidget {
        id: String,
    },
    SetEditMode {
        enabled: bool,
    },
    SetVisible {
        id: String,
        visible: bool,
    },
    RegisterHotkey {
        chord: String,
        command: String,
        reply: oneshot::Sender<Result<Value, String>>,
    },
    UnregisterHotkey {
        chord: String,
        reply: oneshot::Sender<bool>,
    },
    ListHotkeys {
        reply: oneshot::Sender<Vec<Value>>,
    },
    RenderPng {
        layout: ComputedLayout,
        reply: oneshot::Sender<Result<Vec<u8>, String>>,
    },
    Shutdown,
}

/// Handle held by the async daemon engine to send commands to the Win32 STA UI thread.
pub struct UiThreadHandle {
    tx: Sender<UiCommand>,
    wake_hwnd: isize,
    join: Option<JoinHandle<()>>,
}

impl UiThreadHandle {
    pub fn spawn(
        enable_tray: bool,
        event_tx: tokio_mpsc::UnboundedSender<WindowEvent>,
    ) -> Result<Self, DaemonError> {
        let (cmd_tx, cmd_rx) = mpsc::channel::<UiCommand>();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<isize, String>>();

        let join = thread::Builder::new()
            .name("lightitup-ui".into())
            .spawn(move || {
                run_ui_loop(enable_tray, cmd_rx, event_tx, ready_tx);
            })
            .map_err(|e| DaemonError::Ui(format!("failed to spawn UI thread: {e}")))?;

        let wake_hwnd = ready_rx
            .recv()
            .map_err(|_| DaemonError::Ui("UI thread terminated before startup completed".into()))?
            .map_err(DaemonError::Ui)?;

        Ok(Self {
            tx: cmd_tx,
            wake_hwnd,
            join: Some(join),
        })
    }

    pub fn send(&self, cmd: UiCommand) -> Result<(), DaemonError> {
        self.tx
            .send(cmd)
            .map_err(|_| DaemonError::Ui("UI thread command channel closed".into()))?;
        self.wake();
        Ok(())
    }

    fn wake(&self) {
        if self.wake_hwnd != 0 {
            // SAFETY: Valid wake HWND owned by the live UI thread.
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(self.wake_hwnd as *mut _)),
                    WM_APP_WAKE,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
    }

    pub fn shutdown(&mut self) {
        let _ = self.send(UiCommand::Shutdown);
        if let Some(handle) = self.join.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for UiThreadHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

struct LiveUiWidget {
    window: WidgetWindow,
    surface: Option<WidgetCompositionSurface>,
    layer: WindowLayer,
    backdrop: BackdropMode,
    scale: f32,
    locked: bool,
    last_layout: Option<ComputedLayout>,
    _fonts: WidgetFontRegistration,
}

struct UiHostState {
    cmd_rx: Receiver<UiCommand>,
    win_event_tx: Sender<WindowEvent>,
    win_event_rx: Receiver<WindowEvent>,
    async_event_tx: tokio_mpsc::UnboundedSender<WindowEvent>,
    renderer: D2dHeadlessRenderer,
    composition: Option<CompositionEngine>,
    desktop_layer: DesktopLayerController,
    tray: Option<TrayIcon>,
    hotkeys: HotkeyManager,
    widgets: HashMap<String, LiveUiWidget>,
    edit_mode: bool,
    taskbar_created_msg: u32,
}

impl UiHostState {
    fn desktop_hwnds(&self) -> Vec<HWND> {
        self.widgets
            .values()
            .filter(|w| w.layer == WindowLayer::Desktop)
            .map(|w| w.window.hwnd())
            .collect()
    }

    fn drain_window_events(&mut self) {
        while let Ok(ev) = self.win_event_rx.try_recv() {
            let _ = self.async_event_tx.send(ev);
        }
    }

    fn process_commands(&mut self) -> bool {
        let mut raw = Vec::new();
        while let Ok(cmd) = self.cmd_rx.try_recv() {
            raw.push(cmd);
        }
        let batch = coalesce_ui_commands(raw);
        for cmd in batch {
            match cmd {
                UiCommand::UpsertSurface {
                    id,
                    dir,
                    rect,
                    layer,
                    click_through,
                    backdrop,
                    snap_edges,
                    keep_on_screen,
                    scale,
                    locked,
                    layout,
                    reply,
                } => {
                    let res = self.handle_upsert(
                        id,
                        dir,
                        rect,
                        layer,
                        click_through,
                        backdrop,
                        snap_edges,
                        keep_on_screen,
                        scale,
                        locked,
                        layout,
                    );
                    let _ = reply.send(res);
                }
                UiCommand::PresentLayout {
                    id,
                    layout,
                    backdrop,
                    dynamic_size,
                    scale,
                } => {
                    self.handle_present(&id, &layout, backdrop, dynamic_size, scale);
                }
                UiCommand::PreviewResize { id, width, height } => {
                    if let (Some(comp), Some(widget)) =
                        (&self.composition, self.widgets.get_mut(&id))
                        && let Some(surf) = widget.surface.as_mut()
                    {
                        let _ = comp.set_live_preview_size(surf, width, height);
                    }
                }
                UiCommand::SetWidgetFlags { id, locked, layer } => {
                    let mut layer_changed = false;
                    if let Some(widget) = self.widgets.get_mut(&id) {
                        if let Some(l) = locked {
                            widget.locked = l;
                            widget.window.set_locked(l);
                        }
                        if let Some(ly) = layer {
                            widget.layer = ly;
                            widget.window.set_topmost(matches!(
                                ly,
                                WindowLayer::Topmost | WindowLayer::StayTopmost
                            ));
                            self.desktop_layer.apply_window_layer(widget.window.hwnd(), ly);
                            layer_changed = true;
                        }
                    }
                    if layer_changed {
                        let desktop_hwnds = self.desktop_hwnds();
                        if !desktop_hwnds.is_empty() {
                            self.desktop_layer.sync_win_d_stack(&desktop_hwnds);
                        }
                    }
                }
                UiCommand::UpdateWindow {
                    id,
                    rect,
                    layer,
                    click_through,
                    backdrop,
                    reply,
                } => {
                    let res = self.handle_update_window(&id, rect, layer, click_through, backdrop);
                    let _ = reply.send(res);
                }
                UiCommand::SyncSiblings => {
                    self.sync_all_sibling_rects();
                }
                UiCommand::RemoveWidget { id } => {
                    self.widgets.remove(&id);
                    self.sync_all_sibling_rects();
                }
                UiCommand::SetEditMode { enabled } => {
                    self.edit_mode = enabled;
                    for w in self.widgets.values_mut() {
                        w.window.set_edit_mode(enabled);
                    }
                }
                UiCommand::SetVisible { id, visible } => {
                    if let Some(w) = self.widgets.get(&id) {
                        w.window.set_visible(visible);
                        if visible {
                            self.desktop_layer.apply_window_layer(w.window.hwnd(), w.layer);
                        }
                    }
                }
                UiCommand::RegisterHotkey {
                    chord,
                    command,
                    reply,
                } => {
                    let res = self.hotkeys.register(&chord, &command).map(|e| {
                        json!({ "id": e.id, "chord": e.chord, "command": e.command })
                    });
                    let _ = reply.send(res);
                }
                UiCommand::UnregisterHotkey { chord, reply } => {
                    let removed = self.hotkeys.unregister_by_chord(&chord);
                    let _ = reply.send(removed);
                }
                UiCommand::ListHotkeys { reply } => {
                    let list = self
                        .hotkeys
                        .list()
                        .into_iter()
                        .map(|e| json!({ "id": e.id, "chord": e.chord, "command": e.command }))
                        .collect();
                    let _ = reply.send(list);
                }
                UiCommand::RenderPng { layout, reply } => {
                    let res = self
                        .renderer
                        .render_to_png(&layout)
                        .map_err(|e| e.to_string());
                    let _ = reply.send(res);
                }
                UiCommand::Shutdown => {
                    self.widgets.clear();
                    return true;
                }
            }
        }
        false
    }

    fn sync_all_sibling_rects(&mut self) {
        let all_bounds: Vec<(String, Rect)> = self
            .widgets
            .iter()
            .map(|(k, w)| (k.clone(), w.window.current_bounds()))
            .collect();
        for (id, widget) in &mut self.widgets {
            let siblings: Vec<Rect> = all_bounds
                .iter()
                .filter(|(other_id, _)| other_id != id)
                .map(|(_, r)| r.clone())
                .collect();
            widget.window.set_sibling_rects(siblings);
        }
    }

    fn recover_gpu_device(&mut self) {
        warn!("attempting Direct2D / Windows.UI.Composition GPU device-loss recovery");
        for w in self.widgets.values_mut() {
            w.surface = None;
        }
        self.composition = None;

        let new_renderer = match D2dHeadlessRenderer::new() {
            Ok(r) => r,
            Err(err) => {
                warn!("GPU recovery failed creating D2D renderer: {err}");
                return;
            }
        };
        self.renderer = new_renderer;
        self.composition = match CompositionEngine::new(&self.renderer) {
            Ok(c) => Some(c),
            Err(err) => {
                warn!("GPU recovery failed recreating CompositionEngine: {err}");
                None
            }
        };

        if let Some(comp) = &self.composition {
            for (id, w) in &mut self.widgets {
                let bounds = w.window.current_bounds();
                match comp.create_surface(
                    w.window.hwnd(),
                    bounds.width.max(1) as u32,
                    bounds.height.max(1) as u32,
                    w.backdrop,
                ) {
                    Ok(mut surf) => {
                        if let Some(layout) = &w.last_layout {
                            let _ = comp.present_scaled(
                                &mut surf,
                                &self.renderer,
                                layout,
                                w.backdrop,
                                w.scale,
                            );
                        }
                        w.surface = Some(surf);
                    }
                    Err(err) => warn!("GPU recovery create_surface failed for `{id}`: {err}"),
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn handle_upsert(
        &mut self,
        id: String,
        dir: PathBuf,
        rect: Rect,
        layer: WindowLayer,
        click_through: ClickThroughMode,
        backdrop: BackdropMode,
        snap_edges: bool,
        keep_on_screen: bool,
        scale: f32,
        locked: bool,
        layout: ComputedLayout,
    ) -> Result<Rect, String> {
        let scale = scale.clamp(MIN_WIDGET_SCALE, MAX_WIDGET_SCALE);
        let topmost = matches!(layer, WindowLayer::Topmost | WindowLayer::StayTopmost);
        let base_w = layout.width.ceil().max(1.0) as i32;
        let base_h = layout.height.ceil().max(1.0) as i32;
        let hit_rects = layout_to_hit_rects(&layout);
        let fonts = WidgetFontRegistration::load_from_widget_dir(&dir);

        if let Some(existing) = self.widgets.get_mut(&id) {
            existing.layer = layer;
            existing.backdrop = backdrop;
            existing.scale = scale;
            existing.locked = locked;
            existing._fonts = fonts;
            existing.last_layout = Some(layout.clone());
            existing.window.set_click_through(click_through);
            existing.window.set_backdrop(backdrop);
            existing.window.set_snap_config(snap_edges, keep_on_screen);
            existing.window.set_locked(locked);
            existing.window.set_topmost(topmost);
            existing.window.set_scale_and_base(scale, base_w, base_h);
            existing.window.set_bounds(rect.clone());
            existing.window.set_hit_rects(hit_rects);
            self.desktop_layer
                .apply_window_layer(existing.window.hwnd(), layer);
            let mut lost = false;
            if let (Some(comp), Some(surface)) = (&self.composition, existing.surface.as_mut()) {
                if let Err(err) =
                    comp.present_scaled(surface, &self.renderer, &layout, backdrop, scale)
                {
                    lost = is_device_lost_error(&err);
                    warn!("composition present failed for `{id}`: {err}");
                }
            }
            if lost {
                self.recover_gpu_device();
            }
            let out_bounds = self.widgets[&id].window.current_bounds();
            self.sync_all_sibling_rects();
            return Ok(out_bounds);
        }

        let mut window = WidgetWindow::create(
            id.clone(),
            rect.clone(),
            click_through,
            backdrop,
            self.edit_mode,
            self.win_event_tx.clone(),
        )
        .map_err(|e| e.to_string())?;
        window.set_snap_config(snap_edges, keep_on_screen);
        window.set_locked(locked);
        window.set_topmost(topmost);
        window.set_scale_and_base(scale, base_w, base_h);
        window.set_hit_rects(hit_rects);
        self.desktop_layer.apply_window_layer(window.hwnd(), layer);

        let mut surface = match &self.composition {
            Some(comp) => match comp.create_surface(
                window.hwnd(),
                rect.width.max(1) as u32,
                rect.height.max(1) as u32,
                backdrop,
            ) {
                Ok(s) => Some(s),
                Err(err) => {
                    warn!("failed to create Composition surface for `{id}`: {err}");
                    None
                }
            },
            None => None,
        };

        if let (Some(comp), Some(surf)) = (&self.composition, surface.as_mut()) {
            if let Err(err) = comp.present_scaled(surf, &self.renderer, &layout, backdrop, scale) {
                warn!("initial composition present failed for `{id}`: {err}");
            }
        }

        let final_bounds = window.current_bounds();
        self.widgets.insert(
            id,
            LiveUiWidget {
                window,
                surface,
                layer,
                backdrop,
                scale,
                locked,
                last_layout: Some(layout),
                _fonts: fonts,
            },
        );
        self.sync_all_sibling_rects();

        let desktop_hwnds = self.desktop_hwnds();
        if !desktop_hwnds.is_empty() {
            self.desktop_layer.sync_win_d_stack(&desktop_hwnds);
        }

        Ok(final_bounds)
    }

    fn handle_present(
        &mut self,
        id: &str,
        layout: &ComputedLayout,
        backdrop: BackdropMode,
        dynamic_size: bool,
        scale: f32,
    ) {
        let mut size_changed = false;
        let mut lost = false;
        {
            let Some(widget) = self.widgets.get_mut(id) else {
                return;
            };
            let next_scale = scale.clamp(MIN_WIDGET_SCALE, MAX_WIDGET_SCALE);
            let scale_changed = (widget.scale - next_scale).abs() > 1e-4;
            widget.scale = next_scale;
            widget.backdrop = backdrop;
            widget.last_layout = Some(layout.clone());
            let base_w = layout.width.ceil().max(1.0) as i32;
            let base_h = layout.height.ceil().max(1.0) as i32;
            widget.window.set_scale_and_base(next_scale, base_w, base_h);
            widget.window.set_hit_rects(layout_to_hit_rects(layout));
            if dynamic_size || scale_changed {
                let mut bounds = widget.window.current_bounds();
                let new_w = (layout.width * next_scale).ceil().max(1.0) as i32;
                let new_h = (layout.height * next_scale).ceil().max(1.0) as i32;
                if bounds.width != new_w || bounds.height != new_h {
                    bounds.width = new_w;
                    bounds.height = new_h;
                    widget.window.set_bounds(bounds);
                    size_changed = true;
                }
            }
            if let (Some(comp), Some(surf)) = (&self.composition, widget.surface.as_mut()) {
                if let Err(err) =
                    comp.present_scaled(surf, &self.renderer, layout, backdrop, next_scale)
                {
                    lost = is_device_lost_error(&err);
                    warn!("composition present failed for `{id}`: {err}");
                }
            }
        }
        if lost {
            self.recover_gpu_device();
        }
        if size_changed {
            self.sync_all_sibling_rects();
        }
    }

    fn handle_update_window(
        &mut self,
        id: &str,
        rect: Option<Rect>,
        layer: Option<WindowLayer>,
        click_through: Option<ClickThroughMode>,
        backdrop: Option<BackdropMode>,
    ) -> Result<Rect, String> {
        let final_bounds = {
            let Some(widget) = self.widgets.get_mut(id) else {
                return Err(format!("widget `{id}` is not active"));
            };
            if let Some(r) = rect {
                widget.window.set_bounds(r);
            }
            if let Some(ct) = click_through {
                widget.window.set_click_through(ct);
            }
            if let Some(bd) = backdrop {
                widget.backdrop = bd;
                widget.window.set_backdrop(bd);
            }
            if let Some(ly) = layer {
                widget.layer = ly;
                widget.window.set_topmost(matches!(
                    ly,
                    WindowLayer::Topmost | WindowLayer::StayTopmost
                ));
                self.desktop_layer.apply_window_layer(widget.window.hwnd(), ly);
            }
            widget.window.current_bounds()
        };
        self.sync_all_sibling_rects();
        Ok(final_bounds)
    }
}

fn ui_cmd_is_barrier_for(cmd: &UiCommand, target_id: &str) -> bool {
    match cmd {
        UiCommand::UpsertSurface { id, .. }
        | UiCommand::RemoveWidget { id }
        | UiCommand::SetWidgetFlags { id, .. }
        | UiCommand::UpdateWindow { id, .. } => id == target_id,
        UiCommand::Shutdown => true,
        _ => false,
    }
}

fn coalesce_ui_commands(raw: Vec<UiCommand>) -> Vec<UiCommand> {
    let mut out: Vec<UiCommand> = Vec::with_capacity(raw.len());
    for cmd in raw {
        match &cmd {
            UiCommand::PresentLayout { id, .. } => {
                let barrier = out.iter().rposition(|c| ui_cmd_is_barrier_for(c, id));
                while let Some(idx) = out.iter().rposition(|c| {
                    matches!(
                        c,
                        UiCommand::PresentLayout { id: pid, .. }
                            | UiCommand::PreviewResize { id: pid, .. }
                        if pid == id
                    )
                }) {
                    if barrier.is_none_or(|b| idx > b) {
                        out.remove(idx);
                    } else {
                        break;
                    }
                }
                out.push(cmd);
            }
            UiCommand::PreviewResize { id, .. } => {
                let barrier = out.iter().rposition(|c| ui_cmd_is_barrier_for(c, id));
                if let Some(idx) = out.iter().rposition(|c| {
                    matches!(c, UiCommand::PreviewResize { id: pid, .. } if pid == id)
                }) && barrier.is_none_or(|b| idx > b)
                {
                    out.remove(idx);
                }
                out.push(cmd);
            }
            _ => out.push(cmd),
        }
    }
    out
}

fn layout_to_hit_rects(layout: &ComputedLayout) -> Vec<HitRect> {
    layout
        .extract_hit_regions()
        .into_iter()
        .map(|r| HitRect {
            x: r.x,
            y: r.y,
            width: r.width,
            height: r.height,
            key: r.key,
            interactive: r.interactive,
            pickable: r.pickable,
        })
        .collect()
}

fn run_ui_loop(
    enable_tray: bool,
    cmd_rx: Receiver<UiCommand>,
    async_event_tx: tokio_mpsc::UnboundedSender<WindowEvent>,
    ready_tx: Sender<Result<isize, String>>,
) {
    init_dpi_awareness();

    let renderer = match D2dHeadlessRenderer::new() {
        Ok(r) => r,
        Err(err) => {
            let _ = ready_tx.send(Err(format!("D2D renderer init failed: {err}")));
            return;
        }
    };

    let composition = match CompositionEngine::new(&renderer) {
        Ok(c) => {
            info!("Windows.UI.Composition engine initialized on STA UI thread");
            Some(c)
        }
        Err(err) => {
            warn!("Windows.UI.Composition unavailable ({err}); continuing without live surface blit");
            None
        }
    };

    // Create invisible host window for `WM_APP_WAKE`, `WM_APP_TRAY`, `WM_APP_FOREGROUND_CHANGED`, and `TaskbarCreated`.
    let wake_hwnd = unsafe {
        let Ok(hinst) = GetModuleHandleW(None) else {
            let _ = ready_tx.send(Err("GetModuleHandleW failed".into()));
            return;
        };
        let class_name = w!("LightItUpUiHost");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(host_wnd_proc),
            hInstance: hinst.into(),
            lpszClassName: class_name,
            ..Default::default()
        };
        let _ = RegisterClassExW(&wc);
        match CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class_name,
            w!("LightItUpHost"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(hinst.into()),
            None,
        ) {
            Ok(h) => h,
            Err(err) => {
                let _ = ready_tx.send(Err(format!("failed to create UI host HWND: {err}")));
                return;
            }
        }
    };

    let desktop_layer = match DesktopLayerController::new(wake_hwnd) {
        Ok(c) => c,
        Err(err) => {
            unsafe {
                let _ = DestroyWindow(wake_hwnd);
            }
            let _ = ready_tx.send(Err(format!("DesktopLayerController init failed: {err}")));
            return;
        }
    };
    let taskbar_created_msg = desktop_layer.taskbar_created_msg();

    let tray = if enable_tray {
        match TrayIcon::register(wake_hwnd, "LightItUp — Native Desktop Widgets") {
            Ok(t) => Some(t),
            Err(err) => {
                warn!("system tray registration failed: {err}");
                None
            }
        }
    } else {
        None
    };

    let (win_event_tx, win_event_rx) = mpsc::channel();
    let state = Box::new(UiHostState {
        cmd_rx,
        win_event_tx,
        win_event_rx,
        async_event_tx,
        renderer,
        composition,
        desktop_layer,
        tray,
        hotkeys: HotkeyManager::new(wake_hwnd),
        widgets: HashMap::new(),
        edit_mode: false,
        taskbar_created_msg,
    });
    let state_ptr = Box::into_raw(state);

    unsafe {
        SetWindowLongPtrW(wake_hwnd, GWLP_USERDATA, state_ptr as isize);
    }

    let _ = ready_tx.send(Ok(wake_hwnd.0 as isize));

    let mut msg = MSG::default();
    // SAFETY: Standard Win32 STA message pump.
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
            // Drain any window events produced by WndProc callbacks immediately.
            (*state_ptr).drain_window_events();
        }

        SetWindowLongPtrW(wake_hwnd, GWLP_USERDATA, 0);
        drop(Box::from_raw(state_ptr));
        let _ = DestroyWindow(wake_hwnd);
    }
}

unsafe extern "system" fn host_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut UiHostState;
    if ptr.is_null() {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    let state = unsafe { &mut *ptr };

    if msg == WM_APP_WAKE {
        let should_quit = state.process_commands();
        state.drain_window_events();
        if should_quit {
            unsafe { PostQuitMessage(0) };
        }
        return LRESULT(0);
    }

    if msg == WM_APP_FOREGROUND_CHANGED {
        let hwnds = state.desktop_hwnds();
        if !hwnds.is_empty() {
            state.desktop_layer.sync_win_d_stack(&hwnds);
        }
        return LRESULT(0);
    }

    if msg == WM_APP_TRAY {
        if let Some(tray) = &state.tray {
            tray.handle_message(
                (lparam.0 & 0xFFFF) as u32,
                state.edit_mode,
                &state.win_event_tx,
            );
            state.drain_window_events();
        }
        return LRESULT(0);
    }

    if state.taskbar_created_msg != 0 && msg == state.taskbar_created_msg {
        let hwnds = state.desktop_hwnds();
        state.desktop_layer.on_taskbar_created(&hwnds);
        if let Some(tray) = &mut state.tray {
            tray.re_register("LightItUp — Native Desktop Widgets");
        }
        return LRESULT(0);
    }

    if msg == WM_DISPLAYCHANGE {
        let _ = state.win_event_tx.send(WindowEvent::DisplayChanged);
        state.drain_window_events();
        return LRESULT(0);
    }

    if msg == WM_HOTKEY {
        let hk_id = wparam.0 as i32;
        if let Some(hk) = state.hotkeys.lookup(hk_id).cloned() {
            let _ = state.win_event_tx.send(WindowEvent::Hotkey {
                chord: hk.chord,
                command: hk.command,
            });
            state.drain_window_events();
        }
        return LRESULT(0);
    }

    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}
