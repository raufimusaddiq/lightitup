use std::sync::mpsc::Sender;

use lightitup_protocol::{BackdropMode, ClickThroughMode, Rect};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_USE_HOSTBACKDROPBRUSH, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect, ScreenToClient,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetCapture, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT,
    TrackMouseEvent, VK_MENU,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    GWLP_USERDATA, GetClientRect, GetCursorPos, GetWindowLongPtrW, GetWindowRect, HTBOTTOMLEFT,
    HTBOTTOMRIGHT, HTCAPTION, HTCLIENT, HTTOPLEFT, HTTOPRIGHT, HTTRANSPARENT, IDC_ARROW, LoadCursorW,
    MA_NOACTIVATE, MF_CHECKED, MF_GRAYED, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, RegisterClassExW,
    SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOZORDER,
    SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, ShowWindow, TPM_BOTTOMALIGN,
    TPM_LEFTALIGN, TPM_NONOTIFY, TPM_RETURNCMD, TrackPopupMenu, WM_CAPTURECHANGED, WM_CHAR,
    WM_DPICHANGED, WM_EXITSIZEMOVE, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE,
    WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_MOVING, WM_NCDESTROY, WM_NCHITTEST, WM_NCRBUTTONUP,
    WM_RBUTTONUP, WM_SIZING, WMSZ_BOTTOM, WMSZ_BOTTOMLEFT, WMSZ_BOTTOMRIGHT, WMSZ_LEFT, WMSZ_RIGHT,
    WMSZ_TOP, WMSZ_TOPLEFT, WMSZ_TOPRIGHT, WNDCLASSEXW, WS_EX_NOACTIVATE,
    WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::{BOOL, w};

const WM_MOUSELEAVE: u32 = 0x02A3;

use crate::WinError;
use crate::desktop_layer::{to_wide, wide_ptr};
use crate::placement::{clamp_to_rect, snap_rect_to_edges};

/// A single node hit region in widget-local DIP coordinates for node-accurate `WM_NCHITTEST`.
#[derive(Debug, Clone)]
pub struct HitRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub key: Option<String>,
    pub interactive: bool,
    pub pickable: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    RefreshWidget,
    ToggleEditMode,
    ToggleLock,
    ToggleTopmost,
    ResetSize,
    RemoveWidget,
    ReloadAll,
    OpenShowcase,
    ExitDaemon,
}

#[derive(Debug, Clone)]
pub enum WindowEvent {
    Moved {
        id: String,
        x: i32,
        y: i32,
    },
    Resized {
        id: String,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        finished: bool,
    },
    DpiChanged {
        id: String,
        dpi: u32,
        rect: Rect,
    },
    Click {
        id: String,
        node_key: Option<String>,
        x: f32,
        y: f32,
    },
    Wheel {
        id: String,
        node_key: Option<String>,
        delta: i16,
    },
    HoverChanged {
        id: String,
        node_key: Option<String>,
    },
    PointerMove {
        id: String,
        node_key: Option<String>,
        x: f32,
        y: f32,
    },
    ActiveChanged {
        id: String,
        node_key: Option<String>,
    },
    Drag {
        id: String,
        node_key: Option<String>,
        x: f32,
        y: f32,
        value_ratio: f32,
    },
    CharInput {
        id: String,
        node_key: Option<String>,
        ch: char,
    },
    Hotkey {
        chord: String,
        command: String,
    },
    DisplayChanged,
    Menu {
        id: Option<String>,
        action: MenuAction,
    },
}

const CMD_REFRESH_WIDGET: usize = 1001;
const CMD_TOGGLE_EDIT_MODE: usize = 1002;
const CMD_TOGGLE_LOCK: usize = 1005;
const CMD_TOGGLE_TOPMOST: usize = 1006;
const CMD_RESET_SIZE: usize = 1007;
const CMD_REMOVE_WIDGET: usize = 1003;
const CMD_EXIT_DAEMON: usize = 1004;

pub const MIN_WIDGET_SCALE: f32 = 0.4;
pub const MAX_WIDGET_SCALE: f32 = 2.5;
const RESIZE_GRIP_PX: i32 = 12;

struct WindowState {
    id: String,
    click_through: ClickThroughMode,
    edit_mode: bool,
    locked: bool,
    topmost: bool,
    scale: f32,
    base_width: i32,
    base_height: i32,
    sizing_in_progress: bool,
    snap_edges: bool,
    keep_on_screen: bool,
    hit_rects: Vec<HitRect>,
    sibling_rects: Vec<Rect>,
    hovered_key: Option<String>,
    active_key: Option<String>,
    dragging_rect: Option<(Option<String>, f32, f32)>,
    focused_key: Option<String>,
    tracking_leave: bool,
    events: Sender<WindowEvent>,
}

impl WindowState {
    fn to_layout_coords(&self, px: i32, py: i32) -> (f32, f32) {
        let s = self.scale.max(0.1);
        (px as f32 / s, py as f32 / s)
    }

    fn hit_test_full(&self, lx: f32, ly: f32) -> (bool, Option<&HitRect>) {
        let mut hit_opaque = false;
        let mut fallback_rect = None;
        for r in self.hit_rects.iter().rev() {
            if lx >= r.x && lx <= r.x + r.width && ly >= r.y && ly <= r.y + r.height {
                hit_opaque = true;
                if r.interactive {
                    return (true, Some(r));
                }
                if fallback_rect.is_none() {
                    fallback_rect = Some(r);
                }
            }
        }
        (hit_opaque, fallback_rect)
    }

    fn hit_test_local(&self, lx: f32, ly: f32) -> (bool, Option<String>) {
        let (opaque, rect) = self.hit_test_full(lx, ly);
        (opaque, rect.and_then(|r| r.key.clone()))
    }
}

/// Owns a transparent, non-activating, DirectComposition-ready Win32 widget window (`HWND`).
pub struct WidgetWindow {
    hwnd: HWND,
    state_ptr: *mut WindowState,
}

impl WidgetWindow {
    pub fn create(
        id: impl Into<String>,
        rect: Rect,
        click_through: ClickThroughMode,
        backdrop: BackdropMode,
        edit_mode: bool,
        events: Sender<WindowEvent>,
    ) -> Result<Self, WinError> {
        let id = id.into();
        // SAFETY: Called on the Win32 STA UI thread.
        unsafe {
            let hinst = GetModuleHandleW(None)?;
            let class_name = w!("LightItUpWidgetWindow");
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(widget_wnd_proc),
                hInstance: hinst.into(),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                lpszClassName: class_name,
                ..Default::default()
            };
            let _ = RegisterClassExW(&wc);

            let title = to_wide(&format!("LightItUp: {id}"));
            let ex_style = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP;
            let hwnd = CreateWindowExW(
                ex_style,
                class_name,
                wide_ptr(&title),
                WS_POPUP,
                rect.x,
                rect.y,
                rect.width.max(1),
                rect.height.max(1),
                None,
                None,
                Some(hinst.into()),
                None,
            )?;

            let state = Box::new(WindowState {
                id,
                click_through,
                edit_mode,
                locked: false,
                topmost: false,
                scale: 1.0,
                base_width: rect.width.max(1),
                base_height: rect.height.max(1),
                sizing_in_progress: false,
                snap_edges: true,
                keep_on_screen: true,
                hit_rects: Vec::new(),
                sibling_rects: Vec::new(),
                hovered_key: None,
                active_key: None,
                dragging_rect: None,
                focused_key: None,
                tracking_leave: false,
                events,
            });
            let state_ptr = Box::into_raw(state);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);

            apply_host_backdrop_dwm(hwnd, backdrop);
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);

            Ok(Self { hwnd, state_ptr })
        }
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub fn set_hit_rects(&mut self, rects: Vec<HitRect>) {
        // SAFETY: `state_ptr` is uniquely owned by `WidgetWindow` on the UI thread.
        unsafe {
            (*self.state_ptr).hit_rects = rects;
        }
    }

    pub fn set_click_through(&mut self, mode: ClickThroughMode) {
        // SAFETY: `state_ptr` is valid while `WidgetWindow` lives.
        unsafe {
            (*self.state_ptr).click_through = mode;
        }
    }

    pub fn set_edit_mode(&mut self, enabled: bool) {
        // SAFETY: `state_ptr` is valid while `WidgetWindow` lives.
        unsafe {
            (*self.state_ptr).edit_mode = enabled;
        }
    }

    pub fn set_locked(&mut self, locked: bool) {
        // SAFETY: `state_ptr` is valid while `WidgetWindow` lives.
        unsafe {
            (*self.state_ptr).locked = locked;
        }
    }

    pub fn set_topmost(&mut self, topmost: bool) {
        // SAFETY: `state_ptr` is valid while `WidgetWindow` lives.
        unsafe {
            (*self.state_ptr).topmost = topmost;
        }
    }

    pub fn set_scale_and_base(&mut self, scale: f32, base_width: i32, base_height: i32) {
        // SAFETY: `state_ptr` is valid while `WidgetWindow` lives.
        unsafe {
            (*self.state_ptr).scale = scale.clamp(MIN_WIDGET_SCALE, MAX_WIDGET_SCALE);
            (*self.state_ptr).base_width = base_width.max(1);
            (*self.state_ptr).base_height = base_height.max(1);
        }
    }

    pub fn set_snap_config(&mut self, snap_edges: bool, keep_on_screen: bool) {
        // SAFETY: `state_ptr` is valid while `WidgetWindow` lives.
        unsafe {
            (*self.state_ptr).snap_edges = snap_edges;
            (*self.state_ptr).keep_on_screen = keep_on_screen;
        }
    }

    pub fn set_sibling_rects(&mut self, rects: Vec<Rect>) {
        // SAFETY: `state_ptr` is valid while `WidgetWindow` lives.
        unsafe {
            (*self.state_ptr).sibling_rects = rects;
        }
    }

    pub fn set_backdrop(&self, backdrop: BackdropMode) {
        apply_host_backdrop_dwm(self.hwnd, backdrop);
    }

    pub fn set_visible(&self, visible: bool) {
        // SAFETY: Valid widget HWND on the UI thread.
        unsafe {
            let _ = ShowWindow(self.hwnd, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
        }
    }

    pub fn set_bounds(&self, rect: Rect) {
        // SAFETY: Valid widget HWND on the UI thread.
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                None,
                rect.x,
                rect.y,
                rect.width.max(1),
                rect.height.max(1),
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
            );
        }
    }

    pub fn current_bounds(&self) -> Rect {
        let mut rc = RECT::default();
        // SAFETY: Valid widget HWND.
        unsafe {
            let _ = GetWindowRect(self.hwnd, &mut rc);
        }
        Rect {
            x: rc.left,
            y: rc.top,
            width: rc.right - rc.left,
            height: rc.bottom - rc.top,
        }
    }
}

impl Drop for WidgetWindow {
    fn drop(&mut self) {
        // SAFETY: Detach userdata pointer before destroying HWND, then free the Box.
        unsafe {
            if !self.hwnd.0.is_null() {
                SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
                let _ = DestroyWindow(self.hwnd);
            }
            if !self.state_ptr.is_null() {
                drop(Box::from_raw(self.state_ptr));
                self.state_ptr = std::ptr::null_mut();
            }
        }
    }
}

fn apply_host_backdrop_dwm(hwnd: HWND, backdrop: BackdropMode) {
    let enable = BOOL(if backdrop == BackdropMode::None { 0 } else { 1 });
    // SAFETY: Standard DWM window attribute toggle; safely ignored on older OS builds.
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_HOSTBACKDROPBRUSH,
            (&enable as *const BOOL).cast(),
            std::mem::size_of::<BOOL>() as u32,
        );
    }
}

fn loword(val: isize) -> i16 {
    (val & 0xFFFF) as i16
}

fn hiword(val: isize) -> i16 {
    ((val >> 16) & 0xFFFF) as i16
}

fn corner_hit_test(pt: POINT, cw: i32, ch: i32) -> Option<u32> {
    if cw < RESIZE_GRIP_PX * 3 || ch < RESIZE_GRIP_PX * 3 {
        return None;
    }
    let near_left = pt.x >= 0 && pt.x < RESIZE_GRIP_PX;
    let near_right = pt.x >= cw - RESIZE_GRIP_PX && pt.x <= cw;
    let near_top = pt.y >= 0 && pt.y < RESIZE_GRIP_PX;
    let near_bottom = pt.y >= ch - RESIZE_GRIP_PX && pt.y <= ch;
    match (near_top, near_bottom, near_left, near_right) {
        (true, false, true, false) => Some(HTTOPLEFT),
        (true, false, false, true) => Some(HTTOPRIGHT),
        (false, true, true, false) => Some(HTBOTTOMLEFT),
        (false, true, false, true) => Some(HTBOTTOMRIGHT),
        _ => None,
    }
}

unsafe extern "system" fn widget_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut WindowState;
    if ptr.is_null() {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    let state = unsafe { &mut *ptr };

    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_NCHITTEST => {
            let alt_down = (unsafe { GetAsyncKeyState(VK_MENU.0 as i32) } as u16 & 0x8000) != 0;
            let mut pt = POINT {
                x: loword(lparam.0) as i32,
                y: hiword(lparam.0) as i32,
            };
            let _ = unsafe { ScreenToClient(hwnd, &mut pt) };
            let mut client_rc = RECT::default();
            let _ = unsafe { GetClientRect(hwnd, &mut client_rc) };
            let cw = client_rc.right - client_rc.left;
            let ch = client_rc.bottom - client_rc.top;

            if (state.edit_mode || alt_down) && !state.locked {
                if let Some(corner) = corner_hit_test(pt, cw, ch) {
                    return LRESULT(corner as isize);
                }
                return LRESULT(HTCAPTION as isize);
            }

            let (lx, ly) = state.to_layout_coords(pt.x, pt.y);
            let (opaque, hit_rect) = state.hit_test_full(lx, ly);
            let is_interactive = hit_rect.is_some_and(|r| r.interactive);

            match state.click_through {
                ClickThroughMode::Always => LRESULT(HTTRANSPARENT as isize),
                ClickThroughMode::Never => {
                    if is_interactive {
                        LRESULT(HTCLIENT as isize)
                    } else if !state.locked {
                        if let Some(corner) = corner_hit_test(pt, cw, ch) {
                            LRESULT(corner as isize)
                        } else {
                            LRESULT(HTCAPTION as isize)
                        }
                    } else {
                        LRESULT(HTCLIENT as isize)
                    }
                }
                ClickThroughMode::Transparent => {
                    if is_interactive {
                        LRESULT(HTCLIENT as isize)
                    } else if opaque || state.hit_rects.is_empty() {
                        if !state.locked {
                            if let Some(corner) = corner_hit_test(pt, cw, ch) {
                                LRESULT(corner as isize)
                            } else {
                                LRESULT(HTCAPTION as isize)
                            }
                        } else {
                            LRESULT(HTCLIENT as isize)
                        }
                    } else {
                        LRESULT(HTTRANSPARENT as isize)
                    }
                }
            }
        }
        WM_SIZING => {
            if lparam.0 != 0 && !state.locked {
                let rc = unsafe { &mut *(lparam.0 as *mut RECT) };
                let base_w = state.base_width.max(1) as f32;
                let base_h = state.base_height.max(1) as f32;

                let mut max_scale = MAX_WIDGET_SCALE;
                if state.keep_on_screen {
                    let hmon = unsafe { MonitorFromRect(rc, MONITOR_DEFAULTTONEAREST) };
                    let mut mi = MONITORINFO {
                        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                        ..Default::default()
                    };
                    if unsafe { GetMonitorInfoW(hmon, &mut mi) }.as_bool() {
                        let work_w = (mi.rcWork.right - mi.rcWork.left).max(64) as f32;
                        let work_h = (mi.rcWork.bottom - mi.rcWork.top).max(64) as f32;
                        max_scale = max_scale
                            .min(work_w / base_w)
                            .min(work_h / base_h)
                            .max(MIN_WIDGET_SCALE);
                    }
                }
                let min_scale = MIN_WIDGET_SCALE.min(max_scale);

                let cand_w = (rc.right - rc.left).max(1) as f32;
                let cand_h = (rc.bottom - rc.top).max(1) as f32;
                let scale = (((cand_w / base_w) + (cand_h / base_h)) * 0.5).clamp(min_scale, max_scale);
                let new_w = (base_w * scale).round().max(1.0) as i32;
                let new_h = (base_h * scale).round().max(1.0) as i32;

                match wparam.0 as u32 {
                    WMSZ_TOPLEFT => {
                        rc.left = rc.right - new_w;
                        rc.top = rc.bottom - new_h;
                    }
                    WMSZ_TOPRIGHT | WMSZ_TOP => {
                        rc.right = rc.left + new_w;
                        rc.top = rc.bottom - new_h;
                    }
                    WMSZ_BOTTOMLEFT | WMSZ_LEFT => {
                        rc.left = rc.right - new_w;
                        rc.bottom = rc.top + new_h;
                    }
                    WMSZ_BOTTOMRIGHT | WMSZ_RIGHT | WMSZ_BOTTOM | _ => {
                        rc.right = rc.left + new_w;
                        rc.bottom = rc.top + new_h;
                    }
                }

                state.sizing_in_progress = true;
                let _ = state.events.send(WindowEvent::Resized {
                    id: state.id.clone(),
                    x: rc.left,
                    y: rc.top,
                    width: new_w,
                    height: new_h,
                    finished: false,
                });
                return LRESULT(1);
            }
            LRESULT(0)
        }
        WM_MOVING => {
            if lparam.0 != 0 && (state.snap_edges || state.keep_on_screen) {
                let rc = unsafe { &mut *(lparam.0 as *mut RECT) };
                let hmon = unsafe { MonitorFromRect(rc, MONITOR_DEFAULTTONEAREST) };
                let mut mi = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if unsafe { GetMonitorInfoW(hmon, &mut mi) }.as_bool() {
                    let work = Rect {
                        x: mi.rcWork.left,
                        y: mi.rcWork.top,
                        width: mi.rcWork.right - mi.rcWork.left,
                        height: mi.rcWork.bottom - mi.rcWork.top,
                    };
                    let mut cand = Rect {
                        x: rc.left,
                        y: rc.top,
                        width: (rc.right - rc.left).max(1),
                        height: (rc.bottom - rc.top).max(1),
                    };
                    if state.snap_edges {
                        cand = snap_rect_to_edges(cand, &work, &state.sibling_rects, 12);
                    }
                    if state.keep_on_screen {
                        cand = clamp_to_rect(cand, &work);
                    }
                    rc.left = cand.x;
                    rc.top = cand.y;
                    rc.right = cand.x + cand.width;
                    rc.bottom = cand.y + cand.height;
                    return LRESULT(1);
                }
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            if !state.tracking_leave {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                if unsafe { TrackMouseEvent(&mut tme) }.is_ok() {
                    state.tracking_leave = true;
                }
            }
            let (lx, ly) = state.to_layout_coords(loword(lparam.0) as i32, hiword(lparam.0) as i32);
            if let Some((ref drag_key, rx, rw)) = state.dragging_rect
                && (wparam.0 & 0x0001) != 0
            {
                let ratio = ((lx - rx) / rw.max(1.0)).clamp(0.0, 1.0);
                let _ = state.events.send(WindowEvent::Drag {
                    id: state.id.clone(),
                    node_key: drag_key.clone(),
                    x: lx,
                    y: ly,
                    value_ratio: ratio,
                });
            }
            let (_, rect) = state.hit_test_full(lx, ly);
            let is_pickable = rect.is_some_and(|r| r.pickable);
            let key = rect.and_then(|r| r.key.clone());
            if is_pickable {
                let _ = state.events.send(WindowEvent::PointerMove {
                    id: state.id.clone(),
                    node_key: key.clone(),
                    x: lx,
                    y: ly,
                });
            }
            if state.hovered_key != key {
                state.hovered_key = key.clone();
                let _ = state.events.send(WindowEvent::HoverChanged {
                    id: state.id.clone(),
                    node_key: key,
                });
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            state.tracking_leave = false;
            if unsafe { GetCapture() } != hwnd {
                state.dragging_rect = None;
            }
            if state.hovered_key.take().is_some() {
                let _ = state.events.send(WindowEvent::HoverChanged {
                    id: state.id.clone(),
                    node_key: None,
                });
            }
            if state.dragging_rect.is_none() && state.active_key.take().is_some() {
                let _ = state.events.send(WindowEvent::ActiveChanged {
                    id: state.id.clone(),
                    node_key: None,
                });
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let (lx, ly) = state.to_layout_coords(loword(lparam.0) as i32, hiword(lparam.0) as i32);
            let hit = state
                .hit_test_full(lx, ly)
                .1
                .map(|r| (r.key.clone(), r.x, r.width, r.interactive));
            let key = hit.as_ref().and_then(|(k, _, _, _)| k.clone());
            if let Some((ref rkey, rx, rw, true)) = hit {
                state.dragging_rect = Some((rkey.clone(), rx, rw));
                state.focused_key = rkey.clone();
                unsafe {
                    let _ = SetCapture(hwnd);
                }
                let ratio = ((lx - rx) / rw.max(1.0)).clamp(0.0, 1.0);
                let _ = state.events.send(WindowEvent::Drag {
                    id: state.id.clone(),
                    node_key: rkey.clone(),
                    x: lx,
                    y: ly,
                    value_ratio: ratio,
                });
            } else {
                state.dragging_rect = None;
                state.focused_key = None;
            }
            if state.active_key != key {
                state.active_key = key.clone();
                let _ = state.events.send(WindowEvent::ActiveChanged {
                    id: state.id.clone(),
                    node_key: key,
                });
            }
            LRESULT(0)
        }
        WM_EXITSIZEMOVE => {
            let mut rc = RECT::default();
            if unsafe { GetWindowRect(hwnd, &mut rc) }.is_ok() {
                if state.sizing_in_progress {
                    state.sizing_in_progress = false;
                    let w = (rc.right - rc.left).max(1);
                    let h = (rc.bottom - rc.top).max(1);
                    state.scale = (w as f32 / state.base_width.max(1) as f32)
                        .clamp(MIN_WIDGET_SCALE, MAX_WIDGET_SCALE);
                    let _ = state.events.send(WindowEvent::Resized {
                        id: state.id.clone(),
                        x: rc.left,
                        y: rc.top,
                        width: w,
                        height: h,
                        finished: true,
                    });
                } else {
                    let _ = state.events.send(WindowEvent::Moved {
                        id: state.id.clone(),
                        x: rc.left,
                        y: rc.top,
                    });
                }
            } else {
                state.sizing_in_progress = false;
            }
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let dpi = (wparam.0 & 0xFFFF) as u32;
            let suggested = unsafe { &*(lparam.0 as *const RECT) };
            let rect = Rect {
                x: suggested.left,
                y: suggested.top,
                width: suggested.right - suggested.left,
                height: suggested.bottom - suggested.top,
            };
            let _ = unsafe {
                SetWindowPos(
                    hwnd,
                    None,
                    rect.x,
                    rect.y,
                    rect.width.max(1),
                    rect.height.max(1),
                    SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
                )
            };
            let _ = state.events.send(WindowEvent::DpiChanged {
                id: state.id.clone(),
                dpi,
                rect,
            });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let was_dragging = state.dragging_rect.take().is_some();
            if was_dragging && unsafe { GetCapture() } == hwnd {
                let _ = unsafe { ReleaseCapture() };
            }
            if state.active_key.take().is_some() {
                let _ = state.events.send(WindowEvent::ActiveChanged {
                    id: state.id.clone(),
                    node_key: None,
                });
            }
            let (lx, ly) = state.to_layout_coords(loword(lparam.0) as i32, hiword(lparam.0) as i32);
            let (_, key) = state.hit_test_local(lx, ly);
            let _ = state.events.send(WindowEvent::Click {
                id: state.id.clone(),
                node_key: key,
                x: lx,
                y: ly,
            });
            LRESULT(0)
        }
        WM_CAPTURECHANGED => {
            state.dragging_rect = None;
            if state.active_key.take().is_some() {
                let _ = state.events.send(WindowEvent::ActiveChanged {
                    id: state.id.clone(),
                    node_key: None,
                });
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            if wparam.0 == 0x1B {
                // VK_ESCAPE releases focused TextInput state
                state.focused_key = None;
            }
            LRESULT(0)
        }
        WM_CHAR => {
            if let Some(ref fkey) = state.focused_key
                && let Some(ch) = char::from_u32(wparam.0 as u32)
            {
                let _ = state.events.send(WindowEvent::CharInput {
                    id: state.id.clone(),
                    node_key: Some(fkey.clone()),
                    ch,
                });
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = hiword(wparam.0 as isize);
            let mut pt = POINT {
                x: loword(lparam.0) as i32,
                y: hiword(lparam.0) as i32,
            };
            let _ = unsafe { ScreenToClient(hwnd, &mut pt) };
            let (lx, ly) = state.to_layout_coords(pt.x, pt.y);
            let (_, key) = state.hit_test_local(lx, ly);
            let _ = state.events.send(WindowEvent::Wheel {
                id: state.id.clone(),
                node_key: key,
                delta,
            });
            LRESULT(0)
        }
        WM_RBUTTONUP | WM_NCRBUTTONUP => {
            show_widget_context_menu(hwnd, state);
            LRESULT(0)
        }
        WM_NCDESTROY => {
            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn show_widget_context_menu(hwnd: HWND, state: &WindowState) {
    // SAFETY: Standard Win32 popup HMENU created, tracked, and destroyed synchronously.
    unsafe {
        let Ok(menu) = CreatePopupMenu() else {
            return;
        };
        let lock_flags = MF_STRING | if state.locked { MF_CHECKED } else { MF_UNCHECKED };
        let _ = AppendMenuW(menu, lock_flags, CMD_TOGGLE_LOCK, w!("Lock Position & Size"));

        let top_flags = MF_STRING | if state.topmost { MF_CHECKED } else { MF_UNCHECKED };
        let _ = AppendMenuW(menu, top_flags, CMD_TOGGLE_TOPMOST, w!("Always on Top"));

        let reset_flags = MF_STRING
            | if (state.scale - 1.0).abs() < 0.02 {
                MF_GRAYED
            } else {
                MF_UNCHECKED
            };
        let _ = AppendMenuW(menu, reset_flags, CMD_RESET_SIZE, w!("Reset Size (100%)"));

        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(menu, MF_STRING, CMD_REFRESH_WIDGET, w!("Reload Widget"));
        let edit_flags = MF_STRING
            | if state.edit_mode {
                MF_CHECKED
            } else {
                MF_UNCHECKED
            };
        let _ = AppendMenuW(
            menu,
            edit_flags,
            CMD_TOGGLE_EDIT_MODE,
            w!("Edit Mode (Move All)"),
        );
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(menu, MF_STRING, CMD_REMOVE_WIDGET, w!("Close Widget"));
        let _ = AppendMenuW(menu, MF_STRING, CMD_EXIT_DAEMON, w!("Exit LightItUp"));

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_LEFTALIGN | TPM_BOTTOMALIGN,
            pt.x,
            pt.y,
            Some(0),
            hwnd,
            None,
        );
        let _ = DestroyMenu(menu);

        let action = match cmd.0 as usize {
            CMD_TOGGLE_LOCK => Some(MenuAction::ToggleLock),
            CMD_TOGGLE_TOPMOST => Some(MenuAction::ToggleTopmost),
            CMD_RESET_SIZE => Some(MenuAction::ResetSize),
            CMD_REFRESH_WIDGET => Some(MenuAction::RefreshWidget),
            CMD_TOGGLE_EDIT_MODE => Some(MenuAction::ToggleEditMode),
            CMD_REMOVE_WIDGET => Some(MenuAction::RemoveWidget),
            CMD_EXIT_DAEMON => Some(MenuAction::ExitDaemon),
            _ => None,
        };
        if let Some(action) = action {
            let _ = state.events.send(WindowEvent::Menu {
                id: Some(state.id.clone()),
                action,
            });
        }
    }
}
