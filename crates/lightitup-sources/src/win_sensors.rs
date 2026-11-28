//! Native Windows inbox telemetry & control actions (Battery, WASAPI CoreAudio Master Volume,
//! Windows SMTC Media Now-Playing, Foreground Window, and Recycle Bin).

use std::cell::RefCell;
use std::time::Instant;

use chrono::Local;
use lightitup_protocol::{SourceStatus, TopicEnvelope, encode_b64};
use serde_json::{Value, json};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Storage::Streams::{DataReader, InputStreamOptions};
use windows::Win32::Devices::Bluetooth::{
    BLUETOOTH_DEVICE_INFO, BLUETOOTH_DEVICE_SEARCH_PARAMS, BLUETOOTH_FIND_RADIO_PARAMS,
    BluetoothFindDeviceClose, BluetoothFindFirstDevice, BluetoothFindFirstRadio,
    BluetoothFindNextDevice, BluetoothFindRadioClose, HBLUETOOTH_DEVICE_FIND,
};
use windows::Win32::Devices::Display::{
    DestroyPhysicalMonitors, GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR,
    GetPhysicalMonitorsFromHMONITOR, PHYSICAL_MONITOR, SetMonitorBrightness,
};
use windows::Win32::Foundation::{CloseHandle, HANDLE, POINT, RPC_E_CHANGED_MODE};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_MEMORY_SEGMENT_GROUP_LOCAL,
    DXGI_QUERY_VIDEO_MEMORY_INFO, IDXGIAdapter1, IDXGIAdapter3, IDXGIFactory1,
};
use windows::Win32::Graphics::Gdi::{HMONITOR, MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender};
use windows::Win32::NetworkManagement::WiFi::{
    WLAN_CONNECTION_ATTRIBUTES, WLAN_INTERFACE_INFO_LIST, WlanCloseHandle, WlanEnumInterfaces,
    WlanFreeMemory, WlanOpenHandle, WlanQueryInterface, wlan_interface_state_connected,
    wlan_intf_opcode_current_connection,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::UI::Shell::{
    SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND, SHEmptyRecycleBinW, SHQUERYRBINFO,
    SHQueryRecycleBinW, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowTextW, SW_SHOWNORMAL};
use windows::core::{Interface, PCWSTR, w};

fn ensure_com() {
    // SAFETY: Idempotent COM initialization; safely ignores STA already initialized (`RPC_E_CHANGED_MODE`).
    unsafe {
        let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
        if hr.is_err() && hr != RPC_E_CHANGED_MODE {
            let _ = hr;
        }
    }
}

pub fn read_battery_status() -> TopicEnvelope {
    let start = Instant::now();
    let now_ms = Local::now().timestamp_millis();
    let mut status = SYSTEM_POWER_STATUS::default();
    // SAFETY: Standard Win32 power status query.
    match unsafe { GetSystemPowerStatus(&mut status) } {
        Ok(()) => {
            let has_battery = (status.BatteryFlag & 128) == 0 && status.BatteryLifePercent <= 100;
            let ac_online = status.ACLineStatus == 1;
            let charging = (status.BatteryFlag & 8) != 0;
            let percent = if status.BatteryLifePercent <= 100 {
                status.BatteryLifePercent
            } else {
                100
            };
            let life_sec = if status.BatteryLifeTime == u32::MAX {
                None
            } else {
                Some(status.BatteryLifeTime)
            };
            TopicEnvelope {
                topic: "system.battery".into(),
                status: SourceStatus::Ok,
                updated_at_ms: now_ms,
                latency_ms: start.elapsed().as_millis() as u64,
                data: json!({
                    "hasBattery": has_battery,
                    "acOnline": ac_online,
                    "charging": charging,
                    "percent": percent,
                    "lifeTimeSec": life_sec,
                }),
                error: None,
            }
        }
        Err(err) => TopicEnvelope {
            topic: "system.battery".into(),
            status: SourceStatus::Error,
            updated_at_ms: now_ms,
            latency_ms: start.elapsed().as_millis() as u64,
            data: Value::Null,
            error: Some(err.to_string()),
        },
    }
}

thread_local! {
    static CACHED_ENDPOINT_VOL: RefCell<Option<IAudioEndpointVolume>> = const { RefCell::new(None) };
}

fn default_endpoint_volume() -> Result<IAudioEndpointVolume, String> {
    ensure_com();
    // SAFETY: Standard CoreAudio endpoint activation on the default render console device.
    unsafe {
        let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
            .map_err(|e| format!("MMDeviceEnumerator failed: {e}"))?;
        let device = enumerator
            .GetDefaultAudioEndpoint(eRender, eConsole)
            .map_err(|e| format!("GetDefaultAudioEndpoint failed: {e}"))?;
        let vol: IAudioEndpointVolume = device
            .Activate(CLSCTX_ALL, None)
            .map_err(|e| format!("Activate IAudioEndpointVolume failed: {e}"))?;
        Ok(vol)
    }
}

fn with_endpoint_volume<T>(f: impl Fn(&IAudioEndpointVolume) -> Result<T, String>) -> Result<T, String> {
    if let Some(cached) = CACHED_ENDPOINT_VOL.with(|cell| cell.borrow().clone())
        && let Ok(res) = f(&cached)
    {
        return Ok(res);
    }
    let fresh = default_endpoint_volume()?;
    CACHED_ENDPOINT_VOL.with(|cell| {
        *cell.borrow_mut() = Some(fresh.clone());
    });
    f(&fresh)
}

pub fn read_master_volume() -> TopicEnvelope {
    let start = Instant::now();
    let now_ms = Local::now().timestamp_millis();
    match with_endpoint_volume(|vol| unsafe {
        let scalar = vol
            .GetMasterVolumeLevelScalar()
            .map_err(|e| e.to_string())?;
        let muted = vol.GetMute().map_err(|e| e.to_string())?.as_bool();
        let pct = (scalar * 100.0).round() as i32;
        Ok(json!({
            "volume": pct.clamp(0, 100),
            "scalar": (scalar * 1000.0).round() / 1000.0,
            "muted": muted,
        }))
    }) {
        Ok(data) => TopicEnvelope {
            topic: "audio.volume".into(),
            status: SourceStatus::Ok,
            updated_at_ms: now_ms,
            latency_ms: start.elapsed().as_millis() as u64,
            data,
            error: None,
        },
        Err(err) => TopicEnvelope {
            topic: "audio.volume".into(),
            status: SourceStatus::Unavailable,
            updated_at_ms: now_ms,
            latency_ms: start.elapsed().as_millis() as u64,
            data: Value::Null,
            error: Some(err),
        },
    }
}

pub fn set_master_volume_scalar(scalar: f32) -> Result<Value, String> {
    let clamped = scalar.clamp(0.0, 1.0);
    with_endpoint_volume(|vol| unsafe {
        vol.SetMasterVolumeLevelScalar(clamped, std::ptr::null())
            .map_err(|e| e.to_string())?;
        let muted = vol.GetMute().map_err(|e| e.to_string())?.as_bool();
        Ok(json!({
            "volume": (clamped * 100.0).round() as i32,
            "scalar": (clamped * 1000.0).round() / 1000.0,
            "muted": muted,
        }))
    })
}

pub fn adjust_master_volume_delta(delta_pct: f32) -> Result<Value, String> {
    with_endpoint_volume(|vol| unsafe {
        let cur = vol
            .GetMasterVolumeLevelScalar()
            .map_err(|e| e.to_string())?;
        let next = (cur + delta_pct / 100.0).clamp(0.0, 1.0);
        vol.SetMasterVolumeLevelScalar(next, std::ptr::null())
            .map_err(|e| e.to_string())?;
        let muted = vol.GetMute().map_err(|e| e.to_string())?.as_bool();
        Ok(json!({
            "volume": (next * 100.0).round() as i32,
            "scalar": (next * 1000.0).round() / 1000.0,
            "muted": muted,
        }))
    })
}

pub fn toggle_master_mute() -> Result<Value, String> {
    with_endpoint_volume(|vol| unsafe {
        let muted = vol.GetMute().map_err(|e| e.to_string())?.as_bool();
        let next = !muted;
        vol.SetMute(next, std::ptr::null())
            .map_err(|e| e.to_string())?;
        let scalar = vol
            .GetMasterVolumeLevelScalar()
            .map_err(|e| e.to_string())?;
        Ok(json!({
            "volume": (scalar * 100.0).round() as i32,
            "scalar": (scalar * 1000.0).round() / 1000.0,
            "muted": next,
        }))
    })
}

pub fn read_media_now_playing() -> TopicEnvelope {
    let start = Instant::now();
    let now_ms = Local::now().timestamp_millis();
    ensure_com();

    let res = (|| -> Result<Value, String> {
        let mgr = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
            .map_err(|e| e.to_string())?
            .join()
            .map_err(|e| e.to_string())?;
        let Ok(session) = mgr.GetCurrentSession() else {
            return Ok(json!({
                "active": false,
                "status": "stopped",
                "title": "",
                "artist": "",
                "album": "",
            }));
        };
        let props = session
            .TryGetMediaPropertiesAsync()
            .map_err(|e| e.to_string())?
            .join()
            .map_err(|e| e.to_string())?;
        let playback = session.GetPlaybackInfo().map_err(|e| e.to_string())?;
        let status_enum = playback.PlaybackStatus().map_err(|e| e.to_string())?;
        let status_str = match status_enum {
            GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing => "playing",
            GlobalSystemMediaTransportControlsSessionPlaybackStatus::Paused => "paused",
            GlobalSystemMediaTransportControlsSessionPlaybackStatus::Stopped => "stopped",
            GlobalSystemMediaTransportControlsSessionPlaybackStatus::Changing => "changing",
            GlobalSystemMediaTransportControlsSessionPlaybackStatus::Opened => "opened",
            _ => "closed",
        };
        let thumbnail_uri = props
            .Thumbnail()
            .ok()
            .and_then(|thumb| read_thumbnail_data_uri(&thumb));
        Ok(json!({
            "active": status_str == "playing" || status_str == "paused",
            "status": status_str,
            "title": props.Title().map(|s| s.to_string_lossy()).unwrap_or_default(),
            "artist": props.Artist().map(|s| s.to_string_lossy()).unwrap_or_default(),
            "album": props.AlbumTitle().map(|s| s.to_string_lossy()).unwrap_or_default(),
            "appId": session.SourceAppUserModelId().map(|s| s.to_string_lossy()).unwrap_or_default(),
            "thumbnailDataUri": thumbnail_uri,
        }))
    })();

    match res {
        Ok(data) => TopicEnvelope {
            topic: "media.now_playing".into(),
            status: SourceStatus::Ok,
            updated_at_ms: now_ms,
            latency_ms: start.elapsed().as_millis() as u64,
            data,
            error: None,
        },
        Err(err) => TopicEnvelope {
            topic: "media.now_playing".into(),
            status: SourceStatus::Unavailable,
            updated_at_ms: now_ms,
            latency_ms: start.elapsed().as_millis() as u64,
            data: json!({ "active": false, "status": "unavailable" }),
            error: Some(err),
        },
    }
}

pub fn control_media(op: &str) -> Result<Value, String> {
    ensure_com();
    let mgr = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .map_err(|e| e.to_string())?
        .join()
        .map_err(|e| e.to_string())?;
    let session = mgr
        .GetCurrentSession()
        .map_err(|_| "no active Windows media session".to_string())?;
    let ok = match op {
        "media.play_pause" => session
            .TryTogglePlayPauseAsync()
            .map_err(|e| e.to_string())?
            .join()
            .map_err(|e| e.to_string())?,
        "media.next" => session
            .TrySkipNextAsync()
            .map_err(|e| e.to_string())?
            .join()
            .map_err(|e| e.to_string())?,
        "media.prev" => session
            .TrySkipPreviousAsync()
            .map_err(|e| e.to_string())?
            .join()
            .map_err(|e| e.to_string())?,
        other => return Err(format!("unsupported media op `{other}`")),
    };
    Ok(json!({ "op": op, "ok": ok }))
}

pub fn read_foreground_window() -> TopicEnvelope {
    let start = Instant::now();
    let now_ms = Local::now().timestamp_millis();
    // SAFETY: Standard Win32 foreground window title inspection.
    unsafe {
        let hwnd = GetForegroundWindow();
        let mut title = String::new();
        if !hwnd.0.is_null() {
            let mut buf = [0u16; 512];
            let len = GetWindowTextW(hwnd, &mut buf);
            if len > 0 {
                title = String::from_utf16_lossy(&buf[..len as usize]);
            }
        }
        TopicEnvelope {
            topic: "os.window".into(),
            status: SourceStatus::Ok,
            updated_at_ms: now_ms,
            latency_ms: start.elapsed().as_millis() as u64,
            data: json!({
                "hwnd": format!("0x{:X}", hwnd.0 as usize),
                "title": title,
            }),
            error: None,
        }
    }
}

pub fn read_recycle_bin() -> TopicEnvelope {
    let start = Instant::now();
    let now_ms = Local::now().timestamp_millis();
    let mut info = SHQUERYRBINFO {
        cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: Standard Shell recycle bin query across all drives (`PCWSTR::null()`).
    match unsafe { SHQueryRecycleBinW(PCWSTR::null(), &mut info) } {
        Ok(()) => TopicEnvelope {
            topic: "os.recycle_bin".into(),
            status: SourceStatus::Ok,
            updated_at_ms: now_ms,
            latency_ms: start.elapsed().as_millis() as u64,
            data: json!({
                "itemCount": info.i64NumItems,
                "sizeBytes": info.i64Size,
                "empty": info.i64NumItems == 0,
            }),
            error: None,
        },
        Err(err) => TopicEnvelope {
            topic: "os.recycle_bin".into(),
            status: SourceStatus::Unavailable,
            updated_at_ms: now_ms,
            latency_ms: start.elapsed().as_millis() as u64,
            data: Value::Null,
            error: Some(err.to_string()),
        },
    }
}

fn read_thumbnail_data_uri(
    thumb: &windows::Storage::Streams::IRandomAccessStreamReference,
) -> Option<String> {
    let stream = thumb.OpenReadAsync().ok()?.join().ok()?;
    let size = stream.Size().ok()?.min(512 * 1024) as u32;
    if size == 0 {
        return None;
    }
    let reader = DataReader::CreateDataReader(&stream).ok()?;
    let _ = reader.SetInputStreamOptions(InputStreamOptions::ReadAhead);
    let loaded = reader.LoadAsync(size).ok()?.join().ok()?;
    if loaded == 0 {
        return None;
    }
    let mut buf = vec![0u8; loaded as usize];
    reader.ReadBytes(&mut buf).ok()?;
    let mime = if buf.starts_with(&[0xFF, 0xD8]) {
        "image/jpeg"
    } else if buf.starts_with(&[0x89, 0x50, 0x4E, 0x47]) {
        "image/png"
    } else {
        "image/png"
    };
    Some(format!("data:{mime};base64,{}", encode_b64(&buf)))
}

/// Queries primary non-software DXGI adapter name & dedicated local VRAM telemetry (`system.gpu`).
pub fn read_gpu_status() -> TopicEnvelope {
    let start = Instant::now();
    let now_ms = Local::now().timestamp_millis();

    let res = (|| -> Result<Value, String> {
        // SAFETY: Read-only DXGI adapter enumeration & DXGI 1.4 local video memory query.
        unsafe {
            let factory: IDXGIFactory1 =
                CreateDXGIFactory1().map_err(|e| format!("CreateDXGIFactory1 failed: {e}"))?;
            let mut chosen: Option<IDXGIAdapter1> = None;
            let mut idx = 0u32;
            while let Ok(adapter) = factory.EnumAdapters1(idx) {
                idx += 1;
                let Ok(desc) = adapter.GetDesc1() else {
                    continue;
                };
                if (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) == 0 {
                    chosen = Some(adapter);
                    break;
                }
                if chosen.is_none() {
                    chosen = Some(adapter);
                }
            }
            let adapter = chosen.ok_or_else(|| "no DXGI display adapter found".to_string())?;
            let desc = adapter.GetDesc1().map_err(|e| e.to_string())?;
            let len = desc
                .Description
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(desc.Description.len());
            let name = String::from_utf16_lossy(&desc.Description[..len])
                .trim()
                .to_string();
            let dedicated_mb = (desc.DedicatedVideoMemory as f64 / (1024.0 * 1024.0)).round();

            let (vram_used_mb, vram_budget_mb, vram_percent) =
                if let Ok(a3) = adapter.cast::<IDXGIAdapter3>() {
                    let mut info = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
                    if a3
                        .QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut info)
                        .is_ok()
                    {
                        let used = (info.CurrentUsage as f64 / (1024.0 * 1024.0) * 10.0).round() / 10.0;
                        let budget = if info.Budget > 0 {
                            (info.Budget as f64 / (1024.0 * 1024.0)).round()
                        } else {
                            dedicated_mb
                        };
                        let pct = if budget > 0.0 {
                            ((used / budget) * 1000.0).round() / 10.0
                        } else {
                            0.0
                        };
                        (used, budget, pct)
                    } else {
                        (0.0, dedicated_mb, 0.0)
                    }
                } else {
                    (0.0, dedicated_mb, 0.0)
                };

            Ok(json!({
                "name": name,
                "vendorId": desc.VendorId,
                "deviceId": desc.DeviceId,
                "dedicatedVramMb": dedicated_mb,
                "vramUsedMb": vram_used_mb,
                "vramBudgetMb": vram_budget_mb,
                "vramPercent": vram_percent,
            }))
        }
    })();

    match res {
        Ok(data) => TopicEnvelope {
            topic: "system.gpu".into(),
            status: SourceStatus::Ok,
            updated_at_ms: now_ms,
            latency_ms: start.elapsed().as_millis() as u64,
            data,
            error: None,
        },
        Err(err) => TopicEnvelope {
            topic: "system.gpu".into(),
            status: SourceStatus::Unavailable,
            updated_at_ms: now_ms,
            latency_ms: start.elapsed().as_millis() as u64,
            data: Value::Null,
            error: Some(err),
        },
    }
}

struct PhysicalMonitorsGuard(Vec<PHYSICAL_MONITOR>);

impl Drop for PhysicalMonitorsGuard {
    fn drop(&mut self) {
        if !self.0.is_empty() {
            // SAFETY: Valid `PHYSICAL_MONITOR` slice returned by `GetPhysicalMonitorsFromHMONITOR`.
            unsafe {
                let _ = DestroyPhysicalMonitors(&self.0);
            }
        }
    }
}

fn primary_physical_monitors() -> Result<PhysicalMonitorsGuard, String> {
    // SAFETY: Standard Win32 monitor + DDC/CI physical monitor enumeration with RAII guard.
    unsafe {
        let hmon: HMONITOR = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        if hmon.0.is_null() {
            return Err("no primary HMONITOR found".into());
        }
        let mut count = 0u32;
        GetNumberOfPhysicalMonitorsFromHMONITOR(hmon, &mut count)
            .map_err(|e| format!("GetNumberOfPhysicalMonitorsFromHMONITOR failed: {e}"))?;
        if count == 0 {
            return Err("no physical monitors exposed".into());
        }
        let mut list = vec![PHYSICAL_MONITOR::default(); count as usize];
        GetPhysicalMonitorsFromHMONITOR(hmon, &mut list)
            .map_err(|e| format!("GetPhysicalMonitorsFromHMONITOR failed: {e}"))?;
        Ok(PhysicalMonitorsGuard(list))
    }
}

/// Reads DDC/CI physical monitor brightness (`display.brightness`), returning `Unavailable` when unsupported.
pub fn read_display_brightness() -> TopicEnvelope {
    let start = Instant::now();
    let now_ms = Local::now().timestamp_millis();

    let res = (|| -> Result<Value, String> {
        let guard = primary_physical_monitors()?;
        let handle = guard.0[0].hPhysicalMonitor;
        let (mut min, mut cur, mut max) = (0u32, 0u32, 0u32);
        // SAFETY: Valid `hPhysicalMonitor` held by `guard`.
        let ok = unsafe { GetMonitorBrightness(handle, &mut min, &mut cur, &mut max) };
        if ok == 0 {
            return Err("monitor does not support DDC/CI GetMonitorBrightness".into());
        }
        let pct = if max > min {
            (((cur.saturating_sub(min)) as f64 / (max - min) as f64) * 100.0).round() as u32
        } else {
            cur.min(100)
        };
        Ok(json!({
            "percent": pct,
            "current": cur,
            "min": min,
            "max": max,
        }))
    })();

    match res {
        Ok(data) => TopicEnvelope {
            topic: "display.brightness".into(),
            status: SourceStatus::Ok,
            updated_at_ms: now_ms,
            latency_ms: start.elapsed().as_millis() as u64,
            data,
            error: None,
        },
        Err(err) => TopicEnvelope {
            topic: "display.brightness".into(),
            status: SourceStatus::Unavailable,
            updated_at_ms: now_ms,
            latency_ms: start.elapsed().as_millis() as u64,
            data: Value::Null,
            error: Some(err),
        },
    }
}

fn set_or_adjust_display_brightness(
    absolute_pct: Option<u32>,
    delta: Option<i32>,
) -> Result<Value, String> {
    let guard = primary_physical_monitors()?;
    let handle = guard.0[0].hPhysicalMonitor;
    let (mut min, mut cur, mut max) = (0u32, 0u32, 0u32);
    // SAFETY: Valid `hPhysicalMonitor` held by `guard`.
    unsafe {
        if GetMonitorBrightness(handle, &mut min, &mut cur, &mut max) == 0 {
            return Err("monitor does not support DDC/CI brightness control".into());
        }
        let cur_pct = if max > min {
            (((cur.saturating_sub(min)) as f64 / (max - min) as f64) * 100.0).round() as i32
        } else {
            cur.min(100) as i32
        };
        let next_pct = match (absolute_pct, delta) {
            (Some(p), _) => p.min(100),
            (None, Some(d)) => (cur_pct + d).clamp(0, 100) as u32,
            (None, None) => cur_pct.clamp(0, 100) as u32,
        };
        let target = min + ((max.saturating_sub(min) * next_pct) + 50) / 100;
        if SetMonitorBrightness(handle, target) == 0 {
            return Err("SetMonitorBrightness failed".into());
        }
        Ok(json!({
            "percent": next_pct,
            "current": target,
            "min": min,
            "max": max,
        }))
    }
}

/// Sets primary physical monitor brightness (`0..=100` percent) via DDC/CI `SetMonitorBrightness`.
pub fn set_display_brightness(percent: u32) -> Result<Value, String> {
    set_or_adjust_display_brightness(Some(percent), None)
}

struct WlanHandleGuard(HANDLE);

impl Drop for WlanHandleGuard {
    fn drop(&mut self) {
        if !self.0.0.is_null() {
            unsafe {
                let _ = WlanCloseHandle(self.0, None);
            }
        }
    }
}

struct WlanMemGuard(*mut std::ffi::c_void);

impl Drop for WlanMemGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                WlanFreeMemory(self.0);
            }
        }
    }
}

/// Reads active Wi-Fi interface SSID and signal strength via native Windows WLAN API (`os.wifi`).
pub fn read_wifi_status() -> TopicEnvelope {
    let start = Instant::now();
    let now_ms = Local::now().timestamp_millis();

    let res = (|| -> Result<Value, String> {
        // SAFETY: Read-only WLAN API handle/memory queries guarded by RAII `Drop` wrappers.
        unsafe {
            let mut neg_ver = 0u32;
            let mut handle = HANDLE::default();
            let err = WlanOpenHandle(2, None, &mut neg_ver, &mut handle);
            if err != 0 {
                return Err(format!("WlanOpenHandle failed (code {err})"));
            }
            let _hguard = WlanHandleGuard(handle);

            let mut list_ptr: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
            let err = WlanEnumInterfaces(handle, None, &mut list_ptr);
            if err != 0 || list_ptr.is_null() {
                return Err(format!("WlanEnumInterfaces failed (code {err})"));
            }
            let _lguard = WlanMemGuard(list_ptr.cast());

            let list = &*list_ptr;
            let count = list.dwNumberOfItems as usize;
            if count == 0 {
                return Err("no Wi-Fi interfaces present".into());
            }
            let ifaces = std::slice::from_raw_parts(list.InterfaceInfo.as_ptr(), count);

            for iface in ifaces {
                let mut data_sz = 0u32;
                let mut data_ptr: *mut std::ffi::c_void = std::ptr::null_mut();
                if WlanQueryInterface(
                    handle,
                    &iface.InterfaceGuid,
                    wlan_intf_opcode_current_connection,
                    None,
                    &mut data_sz,
                    &mut data_ptr,
                    None,
                ) == 0
                    && !data_ptr.is_null()
                {
                    let _dguard = WlanMemGuard(data_ptr);
                    let attrs = &*(data_ptr.cast::<WLAN_CONNECTION_ATTRIBUTES>());
                    let connected = attrs.isState == wlan_interface_state_connected;
                    let ssid_raw = &attrs.wlanAssociationAttributes.dot11Ssid;
                    let ssid_len = (ssid_raw.uSSIDLength as usize).min(ssid_raw.ucSSID.len());
                    let ssid = String::from_utf8_lossy(&ssid_raw.ucSSID[..ssid_len]).into_owned();
                    let signal = attrs.wlanAssociationAttributes.wlanSignalQuality;
                    let desc_len = iface
                        .strInterfaceDescription
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(iface.strInterfaceDescription.len());
                    let iface_name =
                        String::from_utf16_lossy(&iface.strInterfaceDescription[..desc_len]);
                    return Ok(json!({
                        "connected": connected,
                        "ssid": ssid,
                        "signalPercent": signal,
                        "interfaceName": iface_name,
                    }));
                }
            }

            Ok(json!({
                "connected": false,
                "ssid": "",
                "signalPercent": 0,
                "interfaceName": "",
            }))
        }
    })();

    match res {
        Ok(data) => TopicEnvelope {
            topic: "os.wifi".into(),
            status: SourceStatus::Ok,
            updated_at_ms: now_ms,
            latency_ms: start.elapsed().as_millis() as u64,
            data,
            error: None,
        },
        Err(err) => TopicEnvelope {
            topic: "os.wifi".into(),
            status: SourceStatus::Unavailable,
            updated_at_ms: now_ms,
            latency_ms: start.elapsed().as_millis() as u64,
            data: Value::Null,
            error: Some(err),
        },
    }
}

struct BtDevFindGuard(HBLUETOOTH_DEVICE_FIND);

impl Drop for BtDevFindGuard {
    fn drop(&mut self) {
        if !self.0.0.is_null() {
            unsafe {
                let _ = BluetoothFindDeviceClose(self.0);
            }
        }
    }
}

/// Reads paired/connected Bluetooth devices on the local host (`os.bluetooth`).
pub fn read_bluetooth_status() -> TopicEnvelope {
    let start = Instant::now();
    let now_ms = Local::now().timestamp_millis();

    let res = (|| -> Result<Value, String> {
        // SAFETY: Read-only Bluetooth radio & device discovery with RAII close guards.
        unsafe {
            let rparams = BLUETOOTH_FIND_RADIO_PARAMS {
                dwSize: std::mem::size_of::<BLUETOOTH_FIND_RADIO_PARAMS>() as u32,
            };
            let mut radio_handle = HANDLE::default();
            let Ok(rfind) = BluetoothFindFirstRadio(&rparams, &mut radio_handle) else {
                return Err("no Bluetooth radio adapter found".into());
            };
            let _ = CloseHandle(radio_handle);
            let _ = BluetoothFindRadioClose(rfind);

            let sp = BLUETOOTH_DEVICE_SEARCH_PARAMS {
                dwSize: std::mem::size_of::<BLUETOOTH_DEVICE_SEARCH_PARAMS>() as u32,
                fReturnAuthenticated: true.into(),
                fReturnRemembered: true.into(),
                fReturnUnknown: false.into(),
                fReturnConnected: true.into(),
                fIssueInquiry: false.into(),
                cTimeoutMultiplier: 0,
                hRadio: HANDLE::default(),
            };
            let mut info = BLUETOOTH_DEVICE_INFO {
                dwSize: std::mem::size_of::<BLUETOOTH_DEVICE_INFO>() as u32,
                ..Default::default()
            };
            let Ok(dfind) = BluetoothFindFirstDevice(&sp, &mut info) else {
                return Ok(json!({
                    "available": true,
                    "deviceCount": 0,
                    "connectedCount": 0,
                    "devices": [],
                }));
            };
            let _dguard = BtDevFindGuard(dfind);

            let mut devices = Vec::new();
            let mut connected_count = 0usize;
            loop {
                let name_len = info
                    .szName
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(info.szName.len());
                let name = String::from_utf16_lossy(&info.szName[..name_len]);
                let connected = info.fConnected.as_bool();
                if connected {
                    connected_count += 1;
                }
                devices.push(json!({
                    "name": name,
                    "connected": connected,
                    "authenticated": info.fAuthenticated.as_bool(),
                }));
                if devices.len() >= 32 {
                    break;
                }
                info = BLUETOOTH_DEVICE_INFO {
                    dwSize: std::mem::size_of::<BLUETOOTH_DEVICE_INFO>() as u32,
                    ..Default::default()
                };
                if BluetoothFindNextDevice(dfind, &mut info).is_err() {
                    break;
                }
            }

            Ok(json!({
                "available": true,
                "deviceCount": devices.len(),
                "connectedCount": connected_count,
                "devices": devices,
            }))
        }
    })();

    match res {
        Ok(data) => TopicEnvelope {
            topic: "os.bluetooth".into(),
            status: SourceStatus::Ok,
            updated_at_ms: now_ms,
            latency_ms: start.elapsed().as_millis() as u64,
            data,
            error: None,
        },
        Err(err) => TopicEnvelope {
            topic: "os.bluetooth".into(),
            status: SourceStatus::Unavailable,
            updated_at_ms: now_ms,
            latency_ms: start.elapsed().as_millis() as u64,
            data: Value::Null,
            error: Some(err),
        },
    }
}

struct ClipboardGuard;

impl Drop for ClipboardGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseClipboard();
        }
    }
}

/// Copies UTF-8 text onto the Windows clipboard via `CF_UNICODETEXT`.
pub fn set_clipboard_text(text: &str) -> Result<Value, String> {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = wide.len() * std::mem::size_of::<u16>();
    // SAFETY: Standard Win32 `CF_UNICODETEXT` clipboard transfer with RAII close guard.
    unsafe {
        OpenClipboard(None).map_err(|e| format!("OpenClipboard failed: {e}"))?;
        let _guard = ClipboardGuard;
        EmptyClipboard().map_err(|e| format!("EmptyClipboard failed: {e}"))?;
        let hmem = GlobalAlloc(GMEM_MOVEABLE, bytes)
            .map_err(|e| format!("GlobalAlloc failed: {e}"))?;
        let ptr = GlobalLock(hmem);
        if ptr.is_null() {
            return Err("GlobalLock returned null".into());
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr().cast::<u8>(), ptr.cast::<u8>(), bytes);
        let _ = GlobalUnlock(hmem);
        // CF_UNICODETEXT = 13
        SetClipboardData(13, Some(HANDLE(hmem.0))).map_err(|e| format!("SetClipboardData failed: {e}"))?;
    }
    Ok(json!({ "copiedChars": text.chars().count() }))
}

/// Launches an allowlisted file, application, or `http`/`https` URL via `ShellExecuteW`.
pub fn launch_target(target: &str) -> Result<Value, String> {
    let trimmed = target.trim();
    if trimmed.is_empty() || trimmed.contains(['\n', '\r', '\0']) {
        return Err("invalid launch target".into());
    }
    let wide: Vec<u16> = trimmed.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: Standard Win32 shell verb `"open"` execution.
    let res = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(wide.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if (res.0 as isize) <= 32 {
        return Err(format!("ShellExecuteW failed for `{trimmed}` (code {})", res.0 as isize));
    }
    Ok(json!({ "launched": trimmed }))
}

/// Silently empties the Windows Recycle Bin (`SHEmptyRecycleBinW`).
pub fn empty_recycle_bin() -> Result<Value, String> {
    // SAFETY: Non-UI flag empty across all drives.
    unsafe {
        SHEmptyRecycleBinW(
            None,
            PCWSTR::null(),
            SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND,
        )
        .map_err(|e| format!("SHEmptyRecycleBinW failed: {e}"))?;
    }
    Ok(json!({ "emptied": true }))
}

/// Locks the current Windows desktop session (`LockWorkStation`).
pub fn lock_workstation() -> Result<Value, String> {
    // SAFETY: Standard Win32 workstation lock.
    unsafe { LockWorkStation().map_err(|e| format!("LockWorkStation failed: {e}"))? };
    Ok(json!({ "locked": true }))
}

/// Adjusts primary display brightness by a signed delta (`-100..=100`).
pub fn adjust_display_brightness(delta: i32) -> Result<Value, String> {
    set_or_adjust_display_brightness(None, Some(delta))
}

/// Silently toggles or sets Windows Wi-Fi or Bluetooth radios via WinRT `Windows.Devices.Radios`.
pub fn set_or_toggle_radio(kind_str: &str, desired: Option<bool>) -> Result<Value, String> {
    use windows::Devices::Radios::{Radio, RadioAccessStatus, RadioKind, RadioState};

    let target_kind = match kind_str.trim().to_ascii_lowercase().as_str() {
        "wifi" | "wi-fi" => RadioKind::WiFi,
        "bluetooth" | "bt" => RadioKind::Bluetooth,
        other => return Err(format!("unsupported radio kind `{other}` (expected wifi or bluetooth)")),
    };

    ensure_com();
    let access = Radio::RequestAccessAsync()
        .map_err(|e| format!("Radio::RequestAccessAsync failed: {e}"))?
        .join()
        .map_err(|e| format!("Radio::RequestAccessAsync join failed: {e}"))?;
    if access != RadioAccessStatus::Allowed {
        return Err(format!(
            "Windows denied radio control access ({access:?}); check Windows Privacy → Radios settings"
        ));
    }

    let radios = Radio::GetRadiosAsync()
        .map_err(|e| format!("Radio::GetRadiosAsync failed: {e}"))?
        .join()
        .map_err(|e| format!("Radio::GetRadiosAsync join failed: {e}"))?;

    let mut matched = Vec::new();
    let mut any_on = false;
    for radio in radios {
        if radio.Kind().ok() == Some(target_kind) {
            if radio.State().ok() == Some(RadioState::On) {
                any_on = true;
            }
            matched.push(radio);
        }
    }
    if matched.is_empty() {
        return Err(format!("no `{kind_str}` radio adapter found on this machine"));
    }

    let target_state = match desired {
        Some(true) => RadioState::On,
        Some(false) => RadioState::Off,
        None => {
            if any_on {
                RadioState::Off
            } else {
                RadioState::On
            }
        }
    };

    let mut updated = 0usize;
    for radio in matched {
        let status = radio
            .SetStateAsync(target_state)
            .map_err(|e| format!("Radio::SetStateAsync failed: {e}"))?
            .join()
            .map_err(|e| format!("Radio::SetStateAsync join failed: {e}"))?;
        if status == RadioAccessStatus::Allowed {
            updated += 1;
        }
    }

    Ok(json!({
        "kind": if target_kind == RadioKind::WiFi { "wifi" } else { "bluetooth" },
        "state": if target_state == RadioState::On { "on" } else { "off" },
        "enabled": target_state == RadioState::On,
        "radiosUpdated": updated,
    }))
}
