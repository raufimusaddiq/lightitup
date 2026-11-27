//! Global Windows `RegisterHotKey` manager with deterministic RAII `UnregisterHotKey` cleanup.

use std::collections::HashMap;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, RegisterHotKey,
    UnregisterHotKey,
};

/// Parses a human-readable hotkey chord (e.g. `"Alt+Shift+L"`, `"Ctrl+Alt+F5"`) into Win32
/// `(modifiers, vk)`.
pub fn parse_hotkey_chord(chord: &str) -> Result<(HOT_KEY_MODIFIERS, u32), String> {
    let mut mods = MOD_NOREPEAT;
    let mut key_part: Option<String> = None;

    for raw in chord.split('+') {
        let tok = raw.trim();
        if tok.is_empty() {
            continue;
        }
        match tok.to_ascii_lowercase().as_str() {
            "alt" => mods |= MOD_ALT,
            "ctrl" | "control" => mods |= MOD_CONTROL,
            "shift" => mods |= MOD_SHIFT,
            "win" | "super" => mods |= MOD_WIN,
            other => {
                if key_part.is_some() {
                    return Err(format!("multiple key tokens in hotkey `{chord}`"));
                }
                key_part = Some(other.to_string());
            }
        }
    }

    let k = key_part.ok_or_else(|| format!("missing key token in hotkey `{chord}`"))?;
    let vk: u32 = if k.len() == 1 {
        let ch = k.chars().next().unwrap().to_ascii_uppercase();
        if ch.is_ascii_alphanumeric() {
            ch as u32
        } else {
            return Err(format!("unsupported hotkey character `{k}`"));
        }
    } else if let Some(num) = k.strip_prefix('f').and_then(|s| s.parse::<u32>().ok())
        && (1..=12).contains(&num)
    {
        0x70 + (num - 1)
    } else {
        match k.as_str() {
            "space" => 0x20,
            "tab" => 0x09,
            "enter" | "return" => 0x0D,
            "esc" | "escape" => 0x1B,
            _ => return Err(format!("unsupported hotkey key `{k}`")),
        }
    };

    Ok((mods, vk))
}

#[derive(Debug, Clone)]
pub struct RegisteredHotkey {
    pub id: i32,
    pub chord: String,
    pub command: String,
}

/// Manages global Win32 hotkeys owned by the daemon's UI host `HWND`.
pub struct HotkeyManager {
    hwnd: HWND,
    next_id: i32,
    entries: HashMap<i32, RegisteredHotkey>,
}

impl HotkeyManager {
    pub fn new(hwnd: HWND) -> Self {
        Self {
            hwnd,
            next_id: 1,
            entries: HashMap::new(),
        }
    }

    pub fn register(&mut self, chord: &str, command: &str) -> Result<RegisteredHotkey, String> {
        let (mods, vk) = parse_hotkey_chord(chord)?;
        let id = self.next_id;
        self.next_id += 1;
        // SAFETY: Valid UI thread host `HWND` registering non-repeating system hotkey.
        unsafe {
            RegisterHotKey(Some(self.hwnd), id, mods, vk)
                .map_err(|e| format!("RegisterHotKey(`{chord}`) failed: {e}"))?;
        }
        let entry = RegisteredHotkey {
            id,
            chord: chord.to_string(),
            command: command.to_string(),
        };
        self.entries.insert(id, entry.clone());
        Ok(entry)
    }

    pub fn unregister_by_chord(&mut self, chord: &str) -> bool {
        let target_id = self
            .entries
            .values()
            .find(|e| e.chord.eq_ignore_ascii_case(chord))
            .map(|e| e.id);
        let Some(id) = target_id else {
            return false;
        };
        unsafe {
            let _ = UnregisterHotKey(Some(self.hwnd), id);
        }
        self.entries.remove(&id).is_some()
    }

    pub fn lookup(&self, id: i32) -> Option<&RegisteredHotkey> {
        self.entries.get(&id)
    }

    pub fn list(&self) -> Vec<RegisteredHotkey> {
        self.entries.values().cloned().collect()
    }
}

impl Drop for HotkeyManager {
    fn drop(&mut self) {
        for &id in self.entries.keys() {
            // SAFETY: Unregisters every active hotkey on shutdown.
            unsafe {
                let _ = UnregisterHotKey(Some(self.hwnd), id);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_and_rejects_invalid_hotkey_chords() {
        let (mods, vk) = parse_hotkey_chord("Alt+Shift+L").expect("Alt+Shift+L");
        assert!((mods.0 & MOD_ALT.0) != 0);
        assert!((mods.0 & MOD_SHIFT.0) != 0);
        assert_eq!(vk, 'L' as u32);

        let (mods2, vk2) = parse_hotkey_chord("Ctrl+F5").expect("Ctrl+F5");
        assert!((mods2.0 & MOD_CONTROL.0) != 0);
        assert_eq!(vk2, 0x74);

        assert!(parse_hotkey_chord("Alt+").is_err());
        assert!(parse_hotkey_chord("Ctrl+UnknownKey").is_err());
    }
}
