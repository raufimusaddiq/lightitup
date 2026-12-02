//! Zero-idle-RAM lazy opt-in WebView2 runtime probe and HTML host bridge.
//! Unless a widget explicitly declares `runtime = "webview"`, `WebView2Loader.dll` is never
//! loaded into the daemon process (0 MB WebView2 RAM overhead).

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, FreeLibrary, HMODULE};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE, REG_VALUE_TYPE, RegCloseKey,
    RegOpenKeyExW, RegQueryValueExW,
};
use windows::core::{PCSTR, PCWSTR};

const WEBVIEW2_CLIENT_GUID_SUBKEYS: &[&str] = &[
    r"SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
    r"SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WebView2ProbeReport {
    pub available: bool,
    pub runtime_version: Option<String>,
    pub loader_dll_found: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WebView2HostStatus {
    pub attached: bool,
    pub bridge_html_path: PathBuf,
    pub runtime_version: Option<String>,
    pub message: String,
}

/// A widget id must name exactly one directory directly under `<data_dir>/webview2/`.
/// Rejects empty ids, `.`/`..`, path separators, drive prefixes and interior NULs so
/// a crafted id can never move the session dir outside the webview root.
fn validate_widget_id(widget_id: &str) -> Result<(), String> {
    let invalid = widget_id.is_empty()
        || widget_id == "."
        || widget_id == ".."
        || widget_id.contains('/')
        || widget_id.contains('\\')
        || widget_id.contains(':')
        || widget_id.contains('\0');
    // Also require a single plain path component for platform-specific oddities.
    let single_component = {
        let mut parts = Path::new(widget_id).components();
        matches!(
            (parts.next(), parts.next()),
            (Some(std::path::Component::Normal(_)), None)
        )
    };
    if invalid || !single_component {
        return Err(format!(
            "invalid widget_id {widget_id:?}: expected a single directory name under the webview2 root"
        ));
    }
    Ok(())
}

/// Materializes the bridged WebView2 HTML payload under `<data_dir>/webview2/<widget_id>/index.html`
/// and attempts dynamic lazy loading of `WebView2Loader.dll` only when an opt-in widget loads.
pub fn prepare_webview_session<T: serde::Serialize>(
    data_dir: &Path,
    widget_id: &str,
    entry_html: &str,
    data_map: &T,
    theme: &Value,
) -> Result<WebView2HostStatus, String> {
    validate_widget_id(widget_id)?;
    let probe = detect_webview2_runtime();
    let dir = data_dir.join("webview2").join(widget_id);
    fs::create_dir_all(&dir).map_err(|e| format!("failed to create webview2 dir: {e}"))?;
    let html_path = dir.join("index.html");
    let bridged = build_webview_bridge_html(entry_html, data_map, theme);
    fs::write(&html_path, bridged).map_err(|e| format!("failed to write bridged html: {e}"))?;

    let (attached, message) = match LazyWebView2Loader::load() {
        Ok(_loader) => (
            probe.available,
            format!(
                "WebView2 v{} + Loader active",
                probe.runtime_version.as_deref().unwrap_or("evergreen")
            ),
        ),
        Err(err) => (
            false,
            format!(
                "Bridged HTML ready ({}); runtime={}, {err}",
                html_path.display(),
                probe.runtime_version.as_deref().unwrap_or("none")
            ),
        ),
    };

    Ok(WebView2HostStatus {
        attached,
        bridge_html_path: html_path,
        runtime_version: probe.runtime_version,
        message,
    })
}

struct RegKeyGuard(HKEY);

impl Drop for RegKeyGuard {
    fn drop(&mut self) {
        if !self.0.0.is_null() {
            unsafe {
                let _ = RegCloseKey(self.0);
            }
        }
    }
}

/// Dynamically loaded `WebView2Loader.dll` guard (unloaded deterministically on drop).
pub struct LazyWebView2Loader {
    hmod: HMODULE,
}

impl LazyWebView2Loader {
    pub fn load() -> Result<Self, String> {
        let wide: Vec<u16> = "WebView2Loader.dll\0".encode_utf16().collect();
        // SAFETY: Standard Win32 dynamic DLL probe freed on `Drop`.
        let hmod = unsafe { LoadLibraryW(PCWSTR(wide.as_ptr())) }.map_err(|e| {
            format!("optional `WebView2Loader.dll` not present beside binary/PATH: {e}")
        })?;
        let proc_name = b"CreateCoreWebView2EnvironmentWithOptions\0";
        let sym = unsafe { GetProcAddress(hmod, PCSTR(proc_name.as_ptr())) };
        if sym.is_none() {
            unsafe {
                let _ = FreeLibrary(hmod);
            }
            return Err(
                "WebView2Loader.dll missing CreateCoreWebView2EnvironmentWithOptions".into(),
            );
        }
        Ok(Self { hmod })
    }
}

impl Drop for LazyWebView2Loader {
    fn drop(&mut self) {
        if !self.hmod.0.is_null() {
            // SAFETY: Valid module handle returned by `LoadLibraryW`.
            unsafe {
                let _ = FreeLibrary(self.hmod);
            }
        }
    }
}

/// Probes Windows registry for Evergreen WebView2 Runtime + optional `WebView2Loader.dll`
/// without allocating a browser process.
pub fn detect_webview2_runtime() -> WebView2ProbeReport {
    let runtime_version = query_webview2_version(HKEY_LOCAL_MACHINE)
        .or_else(|| query_webview2_version(HKEY_CURRENT_USER));
    let loader_dll_found = find_loader_dll().is_some();
    WebView2ProbeReport {
        available: runtime_version.is_some(),
        runtime_version,
        loader_dll_found,
    }
}

fn find_loader_dll() -> Option<PathBuf> {
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let beside = dir.join("WebView2Loader.dll");
        if beside.is_file() {
            return Some(beside);
        }
    }
    if let Ok(path_var) = std::env::var("PATH") {
        for p in std::env::split_paths(&path_var) {
            let candidate = p.join("WebView2Loader.dll");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn query_webview2_version(root: HKEY) -> Option<String> {
    let pv_w: Vec<u16> = "pv\0".encode_utf16().collect();
    for subkey in WEBVIEW2_CLIENT_GUID_SUBKEYS {
        let sub_w: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
        let mut hkey = HKEY::default();
        // SAFETY: Read-only EdgeUpdate client version query with RAII handle cleanup.
        unsafe {
            let err = RegOpenKeyExW(
                root,
                PCWSTR(sub_w.as_ptr()),
                Some(0),
                KEY_QUERY_VALUE,
                &mut hkey,
            );
            if err == ERROR_FILE_NOT_FOUND || err.is_err() {
                continue;
            }
            let _guard = RegKeyGuard(hkey);
            let mut val_type = REG_VALUE_TYPE::default();
            let mut size = 0u32;
            if RegQueryValueExW(
                hkey,
                PCWSTR(pv_w.as_ptr()),
                None,
                Some(&mut val_type),
                None,
                Some(&mut size),
            )
            .is_err()
                || size == 0
            {
                continue;
            }
            let mut buf = vec![0u16; (size as usize).div_ceil(2)];
            if RegQueryValueExW(
                hkey,
                PCWSTR(pv_w.as_ptr()),
                None,
                Some(&mut val_type),
                Some(buf.as_mut_ptr().cast()),
                Some(&mut size),
            )
            .is_ok()
            {
                let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
                let ver = String::from_utf16_lossy(&buf[..end]).trim().to_string();
                if !ver.is_empty() && ver != "0.0.0.0" {
                    return Some(ver);
                }
            }
        }
    }
    None
}

/// Serializes a bridge value for embedding inside an inline `<script>` block.
///
/// A raw `</script` (any case) or `<!--` inside a JSON string would terminate or
/// confuse the script element, so every dangerous byte is emitted as a JS/JSON
/// unicode escape. The result is still valid JSON and valid JS embedded in HTML.
fn json_for_script<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_string(value)
        .unwrap_or_else(|_| "{}".into())
        .replace('&', "\\u0026")
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

/// Returns the byte offset just past the opening tag, or `None` when absent.
/// Matches case-insensitively and accepts attributes such as `<head lang="en">`.
fn tag_insertion_point(html: &str, tag: &str) -> Option<usize> {
    let lower = html.to_ascii_lowercase();
    let mut start = 0;
    while let Some(rel) = lower[start..].find(tag) {
        let pos = start + rel;
        let boundary = match lower.as_bytes().get(pos + tag.len()) {
            None => true,
            Some(&b) => b == b'>' || b == b'/' || b.is_ascii_whitespace(),
        };
        if boundary && let Some(gt) = lower[pos..].find('>') {
            return Some(pos + gt + 1);
        }
        start = pos + tag.len();
    }
    None
}

/// Injects the `window.lightitup` data/theme/action bridge into an HTML widget document.
/// Placement precedence: `<head>` first, then `<body>`, otherwise prepend.
pub fn build_webview_bridge_html<T: serde::Serialize>(
    entry_html: &str,
    data_map: &T,
    theme: &Value,
) -> String {
    let data_json = json_for_script(data_map);
    let theme_json = json_for_script(theme);
    let shim = format!(
        r#"<script>window.lightitup={{data:{data_json},theme:{theme_json},invokeAction:(id,args)=>window.chrome&&window.chrome.webview&&window.chrome.webview.postMessage(JSON.stringify({{type:"action",id,args:args||{{}}}}))}};</script>"#
    );
    if let Some(idx) = tag_insertion_point(entry_html, "<head") {
        format!("{}{shim}{}", &entry_html[..idx], &entry_html[idx..])
    } else if let Some(pos) = tag_insertion_point(entry_html, "<body") {
        format!("{}{shim}{}", &entry_html[..pos], &entry_html[pos..])
    } else {
        format!("{shim}{entry_html}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn probes_webview2_and_injects_html_bridge() {
        let probe = detect_webview2_runtime();
        // Should return a clean struct whether or not Evergreen WebView2 is installed on CI.
        let _ = (
            probe.available,
            probe.runtime_version,
            probe.loader_dll_found,
        );

        let html = "<html><head><title>Test</title></head><body>Hi</body></html>";
        let out =
            build_webview_bridge_html(html, &json!({"cpu": 42}), &json!({"accent": "#f97316"}));
        assert!(out.contains("window.lightitup="));
        assert!(out.contains("\"cpu\":42"));
        assert!(out.contains("#f97316"));
    }
}
