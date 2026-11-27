//! Native Windows inbox telemetry & control actions (Battery, WASAPI CoreAudio Master Volume,
//! Windows SMTC Media Now-Playing, Foreground Window, and Recycle Bin).

use std::time::Instant;

use chrono::Local;
use lightitup_protocol::{SourceStatus, TopicEnvelope};
use serde_json::{Value, json};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::UI::Shell::{SHQUERYRBINFO, SHQueryRecycleBinW};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowTextW};
use windows::core::PCWSTR;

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
        Ok(json!({
            "active": status_str == "playing" || status_str == "paused",
            "status": status_str,
            "title": props.Title().map(|s| s.to_string_lossy()).unwrap_or_default(),
            "artist": props.Artist().map(|s| s.to_string_lossy()).unwrap_or_default(),
            "album": props.AlbumTitle().map(|s| s.to_string_lossy()).unwrap_or_default(),
            "appId": session.SourceAppUserModelId().map(|s| s.to_string_lossy()).unwrap_or_default(),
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
