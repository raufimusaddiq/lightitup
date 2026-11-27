//! Windows DPAPI (`CryptProtectData` / `CryptUnprotectData`) user-scoped secret vault
//! supporting `${secret:KEY}` interpolation with zero plaintext stored on disk.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Cryptography::{
    CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
};
use windows::core::w;

#[derive(Debug, Default, Serialize, Deserialize)]
struct VaultFile {
    version: u32,
    /// Map of secret key -> Base64-encoded DPAPI ciphertext blob.
    entries: BTreeMap<String, String>,
}

/// User-scoped encrypted secret store backed by Windows DPAPI (`crypt32.dll`).
pub struct SecretVault {
    path: PathBuf,
}

impl SecretVault {
    pub fn in_dir(data_dir: &Path) -> Self {
        Self {
            path: data_dir.join("secrets.vault.json"),
        }
    }

    pub fn set(&self, key: &str, plaintext: &str) -> Result<(), String> {
        let key = key.trim();
        if key.is_empty() {
            return Err("secret key cannot be empty".into());
        }
        let mut vault = self.load_file()?;
        let cipher = dpapi_protect(plaintext.as_bytes())?;
        vault.entries.insert(key.to_string(), encode_b64(&cipher));
        self.save_file(&vault)
    }

    pub fn get(&self, key: &str) -> Result<Option<String>, String> {
        let vault = self.load_file()?;
        let Some(b64) = vault.entries.get(key) else {
            return Ok(None);
        };
        let cipher = decode_b64(b64)?;
        let plain = dpapi_unprotect(&cipher)?;
        let text = String::from_utf8(plain)
            .map_err(|e| format!("secret `{key}` is not valid UTF-8: {e}"))?;
        Ok(Some(text))
    }

    pub fn delete(&self, key: &str) -> Result<bool, String> {
        let mut vault = self.load_file()?;
        let removed = vault.entries.remove(key).is_some();
        if removed {
            self.save_file(&vault)?;
        }
        Ok(removed)
    }

    pub fn list_keys(&self) -> Result<Vec<String>, String> {
        let vault = self.load_file()?;
        Ok(vault.entries.keys().cloned().collect())
    }

    /// Resolves all `${secret:KEY}` placeholders inside `input`.
    pub fn interpolate(&self, input: &str) -> Result<String, String> {
        if !input.contains("${secret:") {
            return Ok(input.to_string());
        }
        let mut out = String::with_capacity(input.len());
        let mut rest = input;
        while let Some(start) = rest.find("${secret:") {
            out.push_str(&rest[..start]);
            let after = &rest[start + "${secret:".len()..];
            let Some(end) = after.find('}') else {
                out.push_str(&rest[start..]);
                return Ok(out);
            };
            let key = after[..end].trim();
            let val = self
                .get(key)?
                .ok_or_else(|| format!("missing secret `{key}` in DPAPI vault"))?;
            out.push_str(&val);
            rest = &after[end + 1..];
        }
        out.push_str(rest);
        Ok(out)
    }

    fn load_file(&self) -> Result<VaultFile, String> {
        if !self.path.exists() {
            return Ok(VaultFile {
                version: 1,
                entries: BTreeMap::new(),
            });
        }
        let raw = fs::read_to_string(&self.path)
            .map_err(|e| format!("failed to read vault `{}`: {e}", self.path.display()))?;
        serde_json::from_str(&raw).map_err(|e| format!("corrupt vault file: {e}"))
    }

    fn save_file(&self, vault: &VaultFile) -> Result<(), String> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string_pretty(vault).map_err(|e| e.to_string())?;
        fs::write(&self.path, json).map_err(|e| e.to_string())
    }
}

fn dpapi_protect(plain: &[u8]) -> Result<Vec<u8>, String> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: plain.len() as u32,
        pbData: plain.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    // SAFETY: Standard DPAPI encryption scoped to the current Windows user account.
    unsafe {
        CryptProtectData(
            &input,
            w!("LightItUpSecret"),
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
        .map_err(|e| format!("CryptProtectData failed: {e}"))?;
        let slice = std::slice::from_raw_parts(output.pbData, output.cbData as usize);
        let bytes = slice.to_vec();
        let _ = LocalFree(Some(HLOCAL(output.pbData.cast())));
        Ok(bytes)
    }
}

fn dpapi_unprotect(cipher: &[u8]) -> Result<Vec<u8>, String> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: cipher.len() as u32,
        pbData: cipher.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    // SAFETY: Standard DPAPI decryption matching `dpapi_protect`.
    unsafe {
        CryptUnprotectData(
            &input,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
        .map_err(|e| format!("CryptUnprotectData failed: {e}"))?;
        let slice = std::slice::from_raw_parts(output.pbData, output.cbData as usize);
        let bytes = slice.to_vec();
        let _ = LocalFree(Some(HLOCAL(output.pbData.cast())));
        Ok(bytes)
    }
}

pub fn encode_b64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

pub fn decode_b64(s: &str) -> Result<Vec<u8>, String> {
    fn val(c: u8) -> Option<u32> {
        match c {
            b'A'..=b'Z' => Some((c - b'A') as u32),
            b'a'..=b'z' => Some((c - b'a' + 26) as u32),
            b'0'..=b'9' => Some((c - b'0' + 52) as u32),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let clean: Vec<u8> = s.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if !clean.len().is_multiple_of(4) {
        return Err("invalid base64 length".into());
    }
    let mut out = Vec::with_capacity((clean.len() / 4) * 3);
    for chunk in clean.chunks_exact(4) {
        let a = val(chunk[0]).ok_or("invalid base64 char")?;
        let b = val(chunk[1]).ok_or("invalid base64 char")?;
        let c = if chunk[2] == b'=' {
            0
        } else {
            val(chunk[2]).ok_or("invalid base64 char")?
        };
        let d = if chunk[3] == b'=' {
            0
        } else {
            val(chunk[3]).ok_or("invalid base64 char")?
        };
        let n = (a << 18) | (b << 12) | (c << 6) | d;
        out.push(((n >> 16) & 0xFF) as u8);
        if chunk[2] != b'=' {
            out.push(((n >> 8) & 0xFF) as u8);
        }
        if chunk[3] != b'=' {
            out.push((n & 0xFF) as u8);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpapi_vault_encrypts_interpolates_and_deletes() {
        let dir = std::env::temp_dir().join("lightitup-dpapi-vault-test");
        let _ = fs::remove_dir_all(&dir);
        let vault = SecretVault::in_dir(&dir);

        vault.set("OPENAI_KEY", "sk-test-secret-42").expect("set secret");
        assert_eq!(vault.list_keys().unwrap(), vec!["OPENAI_KEY".to_string()]);

        // Confirm on-disk file does NOT contain plaintext secret!
        let disk = fs::read_to_string(dir.join("secrets.vault.json")).unwrap();
        assert!(!disk.contains("sk-test-secret-42"));

        assert_eq!(
            vault.get("OPENAI_KEY").unwrap().as_deref(),
            Some("sk-test-secret-42")
        );
        assert_eq!(
            vault.interpolate("Bearer ${secret:OPENAI_KEY}").unwrap(),
            "Bearer sk-test-secret-42"
        );
        assert!(vault.delete("OPENAI_KEY").unwrap());
        assert_eq!(vault.get("OPENAI_KEY").unwrap(), None);

        let _ = fs::remove_dir_all(&dir);
    }
}
