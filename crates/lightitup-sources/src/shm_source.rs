use std::ffi::c_void;
use std::time::Instant;

use chrono::Local;
use lightitup_protocol::{SourceStatus, TopicEnvelope};
use serde_json::{Value, json};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Memory::{
    FILE_MAP_READ, MEMORY_BASIC_INFORMATION, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile,
    OpenFileMappingW, UnmapViewOfFile, VirtualQuery,
};
use windows::core::PCWSTR;

use crate::encode_b64;

const DEFAULT_SHM_MAX_BYTES: usize = 4096;
const HARD_SHM_CAP_BYTES: usize = 1_048_576;

struct MappingHandleGuard(HANDLE);

impl Drop for MappingHandleGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: Valid section handle owned exclusively by this guard.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

struct MappedViewGuard(MEMORY_MAPPED_VIEW_ADDRESS);

impl Drop for MappedViewGuard {
    fn drop(&mut self) {
        if !self.0.Value.is_null() {
            // SAFETY: Valid mapped view returned by `MapViewOfFile`.
            unsafe {
                let _ = UnmapViewOfFile(self.0);
            }
        }
    }
}

/// Reads bytes from any Windows named shared-memory section (`OpenFileMappingW` + `MapViewOfFile`)
/// using deterministic RAII handle & view teardown so zero kernel handles leak.
pub fn read_shm_source(topic: &str, name: &str, max_bytes: Option<usize>) -> TopicEnvelope {
    let start = Instant::now();
    let now_ms = Local::now().timestamp_millis();
    let cap = max_bytes
        .unwrap_or(DEFAULT_SHM_MAX_BYTES)
        .clamp(1, HARD_SHM_CAP_BYTES);

    match read_shm_bytes(name, cap) {
        Ok(bytes) => {
            let preview_len = bytes.len().min(64);
            let hex_preview: String = bytes[..preview_len]
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            TopicEnvelope {
                topic: topic.to_string(),
                status: SourceStatus::Ok,
                updated_at_ms: now_ms,
                latency_ms: start.elapsed().as_millis() as u64,
                data: json!({
                    "name": name,
                    "bytesLen": bytes.len(),
                    "base64": encode_b64(&bytes),
                    "hexPreview": hex_preview,
                }),
                error: None,
            }
        }
        Err(err) => TopicEnvelope {
            topic: topic.to_string(),
            status: SourceStatus::Unavailable,
            updated_at_ms: now_ms,
            latency_ms: start.elapsed().as_millis() as u64,
            data: Value::Null,
            error: Some(err),
        },
    }
}

fn read_shm_bytes(name: &str, cap: usize) -> Result<Vec<u8>, String> {
    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: Read-only access to an existing named Windows shared-memory mapping with RAII guards.
    unsafe {
        let handle = OpenFileMappingW(FILE_MAP_READ.0, false, PCWSTR(wide.as_ptr()))
            .map_err(|e| format!("failed to open shared memory `{name}`: {e}"))?;
        let handle_guard = MappingHandleGuard(handle);

        // Passing `0` maps the entire section; we then query `RegionSize` and clamp to `cap`
        // so sections smaller than `cap` never fail with `ERROR_ACCESS_DENIED`.
        let view = MapViewOfFile(handle_guard.0, FILE_MAP_READ, 0, 0, 0);
        if view.Value.is_null() {
            return Err(format!("MapViewOfFile failed for shared memory `{name}`"));
        }
        let view_guard = MappedViewGuard(view);

        let mut mbi = MEMORY_BASIC_INFORMATION::default();
        let queried = VirtualQuery(
            Some(view_guard.0.Value as *const c_void),
            &mut mbi,
            std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
        );
        let available = if queried > 0 && mbi.RegionSize > 0 {
            mbi.RegionSize
        } else {
            cap
        };
        let to_copy = cap.min(available);
        let slice = std::slice::from_raw_parts(view_guard.0.Value.cast::<u8>(), to_copy);
        Ok(slice.to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr::copy_nonoverlapping;
    use windows::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows::Win32::System::Memory::{CreateFileMappingW, FILE_MAP_WRITE, PAGE_READWRITE};

    #[test]
    fn reads_named_windows_shared_memory_and_cleans_handles() {
        let nonce = Local::now().timestamp_nanos_opt().unwrap_or(1);
        let map_name = format!("Local\\LightItUpShmTest_{nonce}");
        let wide: Vec<u16> = map_name.encode_utf16().chain(std::iter::once(0)).collect();

        // Create temporary named pagefile-backed shared memory mapping owned by this test.
        let handle = unsafe {
            CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                None,
                PAGE_READWRITE,
                0,
                256,
                PCWSTR(wide.as_ptr()),
            )
            .expect("CreateFileMappingW should succeed")
        };
        let _owner_guard = MappingHandleGuard(handle);

        let view = unsafe { MapViewOfFile(handle, FILE_MAP_WRITE, 0, 0, 256) };
        assert!(!view.Value.is_null(), "MapViewOfFile write view failed");
        let _write_view_guard = MappedViewGuard(view);

        let payload = b"RTSS\x01\x02\x03\x04";
        unsafe {
            copy_nonoverlapping(payload.as_ptr(), view.Value.cast::<u8>(), payload.len());
        }

        let env = read_shm_source("shm-test", &map_name, Some(8));
        assert_eq!(env.status, SourceStatus::Ok, "error: {:?}", env.error);
        assert_eq!(env.data["bytesLen"], 8);
        assert_eq!(env.data["base64"], encode_b64(payload));
        assert_eq!(env.data["hexPreview"], "5254535301020304");
    }
}
