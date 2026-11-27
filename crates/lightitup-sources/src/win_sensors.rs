//! Native Windows inbox telemetry & control actions (Battery, WASAPI CoreAudio Master Volume,
//! Windows SMTC Media Now-Playing, Foreground Window, and Recycle Bin).

use std::time::Instant;

use chrono::Local;
use lightitup_protocol::{SourceStatus, TopicEnvelope, encode_b64};
use serde_json::{Value, json};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Storage::Streams::{DataReader, InputStreamOptions};
use windows::Win32::Devices::Display::{
    DestroyPhysicalMonitors, GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR,
    GetPhysicalMonitorsFromHMONITOR, PHYSICAL_MONITOR, SetMonitorBrightness,
};
use windows::Win32::Foundation::{POINT, RPC_E_CHANGED_MODE};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_MEMORY_SEGMENT_GROUP_LOCAL,
    DXGI_QUERY_VIDEO_MEMORY_INFO, IDXGIAdapter1, IDXGIAdapter3, IDXGIFactory1,
};
use windows::Win32::Graphics::Gdi::{HMONITOR, MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::UI::Shell::{SHQUERYRBINFO, SHQueryRecycleBinW};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowTextW};
use windows::core::{Interface, PCWSTR};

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

pub fn read_master_volume() -> TopicEnvelope {
    let start = Instant::now();
    let now_ms = Local::now().timestamp_millis();
    match (|| -> Result<Value, String> {
        let vol = default_endpoint_volume()?;
        unsafe {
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
        }
    })() {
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
    let vol = default_endpoint_volume()?;
    unsafe {
        vol.SetMasterVolumeLevelScalar(clamped, std::ptr::null())
            .map_err(|e| e.to_string())?;
        let muted = vol.GetMute().map_err(|e| e.to_string())?.as_bool();
        Ok(json!({
            "volume": (clamped * 100.0).round() as i32,
            "scalar": clamped,
            "muted": muted,
        }))
    }
}

pub fn adjust_master_volume_delta(delta_pct: f32) -> Result<Value, String> {
    let vol = default_endpoint_volume()?;
    unsafe {
        let cur = vol
            .GetMasterVolumeLevelScalar()
            .map_err(|e| e.to_string())?;
        let next = (cur + delta_pct / 100.0).clamp(0.0, 1.0);
        vol.SetMasterVolumeLevelScalar(next, std::ptr::null())
            .map_err(|e| e.to_string())?;
        let muted = vol.GetMute().map_err(|e| e.to_string())?.as_bool();
        Ok(json!({
            "volume": (next * 100.0).round() as i32,
            "scalar": next,
            "muted": muted,
        }))
    }
}

pub fn toggle_master_mute() -> Result<Value, String> {
    let vol = default_endpoint_volume()?;
    unsafe {
        let muted = vol.GetMute().map_err(|e| e.to_string())?.as_bool();
        let next = !muted;
        vol.SetMute(next, std::ptr::null())
            .map_err(|e| e.to_string())?;
        let scalar = vol
            .GetMasterVolumeLevelScalar()
            .map_err(|e| e.to_string())?;
        Ok(json!({
            "volume": (scalar * 100.0).round() as i32,
            "muted": next,
        }))
    }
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

/// Sets primary physical monitor brightness (`0..=100` percent) via DDC/CI `SetMonitorBrightness`.
pub fn set_display_brightness(percent: u32) -> Result<Value, String> {
    let pct = percent.min(100);
    let guard = primary_physical_monitors()?;
    let handle = guard.0[0].hPhysicalMonitor;
    let (mut min, mut cur, mut max) = (0u32, 0u32, 0u32);
    // SAFETY: Valid `hPhysicalMonitor` held by `guard`.
    unsafe {
        if GetMonitorBrightness(handle, &mut min, &mut cur, &mut max) == 0 {
            return Err("monitor does not support DDC/CI brightness control".into());
        }
        let target = min + ((max.saturating_sub(min) * pct) + 50) / 100;
        if SetMonitorBrightness(handle, target) == 0 {
            return Err("SetMonitorBrightness failed".into());
        }
    }
    Ok(json!({ "percent": pct }))
}
