//! Shared zero-dependency Base64 encode/decode helpers used across workspace crates.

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

/// Decodes RFC 4648 base64, rejecting padding anywhere but the final quad and
/// rejecting non-zero trailing bits (a non-canonical encoding).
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
    let quads = clean.len() / 4;
    let mut out = Vec::with_capacity(quads * 3);
    for (i, chunk) in clean.chunks_exact(4).enumerate() {
        let pads = match (chunk[2], chunk[3]) {
            (b'=', b'=') => 2,
            (_, b'=') => 1,
            (b'=', _) => return Err("invalid base64 padding".into()),
            _ => 0,
        };
        if pads > 0 && i + 1 != quads {
            return Err("base64 padding is only allowed at the end".into());
        }
        let a = val(chunk[0]).ok_or("invalid base64 char")?;
        let b = val(chunk[1]).ok_or("invalid base64 char")?;
        let c = if pads == 2 {
            0
        } else {
            val(chunk[2]).ok_or("invalid base64 char")?
        };
        let d = if pads == 0 {
            val(chunk[3]).ok_or("invalid base64 char")?
        } else {
            0
        };
        if pads == 2 && b & 0x0F != 0 {
            return Err("non-canonical base64 trailing bits".into());
        }
        if pads == 1 && c & 0x03 != 0 {
            return Err("non-canonical base64 trailing bits".into());
        }
        let n = (a << 18) | (b << 12) | (c << 6) | d;
        out.push(((n >> 16) & 0xFF) as u8);
        if pads < 2 {
            out.push(((n >> 8) & 0xFF) as u8);
        }
        if pads == 0 {
            out.push((n & 0xFF) as u8);
        }
    }
    Ok(out)
}
