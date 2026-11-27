//! Opt-in per-user Windows auto-start registry helper (`HKCU\...\CurrentVersion\Run`)
//! with strict RAII `HKEY` closing on drop.

use std::path::Path;

use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ,
    REG_VALUE_TYPE, RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW,
    RegQueryValueExW, RegSetValueExW,
};
use windows::core::PCWSTR;

use crate::WinError;
use crate::desktop_layer::to_wide;

const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "LightItUp";

struct RegKeyGuard(HKEY);

impl Drop for RegKeyGuard {
    fn drop(&mut self) {
        if !self.0.0.is_null() {
            // SAFETY: Valid `HKEY` opened by `RegOpenKeyExW` or `RegCreateKeyExW`.
            unsafe {
                let _ = RegCloseKey(self.0);
            }
        }
    }
}

/// Formats the deterministic auto-start command stored in the HKCU Run value.
pub fn format_autostart_command(exe_path: &Path) -> String {
    format!("\"{}\" daemon run", exe_path.display())
}

/// Reads the current user's `HKCU\...\Run\LightItUp` auto-start command if enabled.
pub fn get_autostart_status() -> Result<Option<String>, WinError> {
    let subkey_w = to_wide(RUN_SUBKEY);
    let val_w = to_wide(VALUE_NAME);
    let mut hkey = HKEY::default();
    // SAFETY: Read-only HKCU Run key query with RAII handle close.
    unsafe {
        let open_err = RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey_w.as_ptr()),
            Some(0),
            KEY_QUERY_VALUE,
            &mut hkey,
        );
        if open_err == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        open_err.ok()?;
        let _guard = RegKeyGuard(hkey);

        let mut val_type = REG_VALUE_TYPE::default();
        let mut size = 0u32;
        let query_sz = RegQueryValueExW(
            hkey,
            PCWSTR(val_w.as_ptr()),
            None,
            Some(&mut val_type),
            None,
            Some(&mut size),
        );
        if query_sz == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        query_sz.ok()?;
        if size == 0 {
            return Ok(Some(String::new()));
        }
        let mut buf = vec![0u16; (size as usize).div_ceil(2)];
        RegQueryValueExW(
            hkey,
            PCWSTR(val_w.as_ptr()),
            None,
            Some(&mut val_type),
            Some(buf.as_mut_ptr().cast()),
            Some(&mut size),
        )
        .ok()?;
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Ok(Some(String::from_utf16_lossy(&buf[..end])))
    }
}

/// Registers LightItUp to launch automatically at Windows login under `HKCU\...\Run`.
pub fn enable_autostart(exe_path: &Path) -> Result<String, WinError> {
    let subkey_w = to_wide(RUN_SUBKEY);
    let val_w = to_wide(VALUE_NAME);
    let cmd = format_autostart_command(exe_path);
    let cmd_w = to_wide(&cmd);
    let mut hkey = HKEY::default();

    // SAFETY: Standard HKCU Run write with RAII handle close.
    unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey_w.as_ptr()),
            Some(0),
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut hkey,
            None,
        )
        .ok()?;
        let _guard = RegKeyGuard(hkey);
        let bytes = std::slice::from_raw_parts(cmd_w.as_ptr().cast::<u8>(), cmd_w.len() * 2);
        RegSetValueExW(hkey, PCWSTR(val_w.as_ptr()), Some(0), REG_SZ, Some(bytes)).ok()?;
    }
    Ok(cmd)
}

/// Removes the LightItUp `HKCU\...\Run` entry if present. Returns `true` if a value existed.
pub fn disable_autostart() -> Result<bool, WinError> {
    let subkey_w = to_wide(RUN_SUBKEY);
    let val_w = to_wide(VALUE_NAME);
    let mut hkey = HKEY::default();

    // SAFETY: Standard HKCU Run delete with RAII handle close.
    unsafe {
        let open_err = RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey_w.as_ptr()),
            Some(0),
            KEY_SET_VALUE,
            &mut hkey,
        );
        if open_err == ERROR_FILE_NOT_FOUND {
            return Ok(false);
        }
        open_err.ok()?;
        let _guard = RegKeyGuard(hkey);
        let del_err = RegDeleteValueW(hkey, PCWSTR(val_w.as_ptr()));
        if del_err == ERROR_FILE_NOT_FOUND {
            return Ok(false);
        }
        del_err.ok()?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_quoted_autostart_command_and_queries_safely() {
        let cmd = format_autostart_command(Path::new(r"C:\Program Files\LightItUp\lightitup.exe"));
        assert_eq!(cmd, r#""C:\Program Files\LightItUp\lightitup.exe" daemon run"#);
        let _ = get_autostart_status().expect("HKCU Run query should not error");
    }
}
