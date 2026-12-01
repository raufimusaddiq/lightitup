#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Rgba {
    pub const TRANSPARENT: Self = Self {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.0,
    };
    pub const WHITE: Self = Self {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 1.0,
    };
    pub const BLACK: Self = Self {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    };

    pub fn with_alpha(self, alpha: f32) -> Self {
        // A non-finite product (NaN/Inf from a non-finite factor) cannot be
        // clamped meaningfully; collapse it to fully transparent so the result
        // is always finite and inside [0, 1].
        let prod = self.a * alpha;
        let a = if prod.is_finite() {
            prod.clamp(0.0, 1.0)
        } else {
            0.0
        };
        Self { a, ..self }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GradientStop {
    pub offset: f32,
    pub color: Rgba,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PaintFill {
    Solid(Rgba),
    LinearGradient {
        angle_deg: f32,
        stops: Vec<GradientStop>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowSpec {
    pub offset_x: f32,
    pub offset_y: f32,
    pub blur: f32,
    pub color: Rgba,
}

pub fn parse_paint(input: &str) -> Option<PaintFill> {
    let trimmed = input.trim();
    if let Some(inner) = trimmed
        .strip_prefix("linear-gradient(")
        .and_then(|s| s.strip_suffix(')'))
    {
        return parse_linear_gradient(inner);
    }
    parse_color(trimmed).map(PaintFill::Solid)
}

fn parse_linear_gradient(inner: &str) -> Option<PaintFill> {
    let parts = split_top_level_commas(inner);
    if parts.is_empty() {
        return None;
    }

    let mut idx = 0usize;
    let mut angle_deg = 180.0f32;
    if let Some(angle) = parse_gradient_angle(parts[0]) {
        angle_deg = angle;
        idx = 1;
    }

    let stop_parts = &parts[idx..];
    if stop_parts.is_empty() {
        return None;
    }

    let mut raw_stops: Vec<(Option<f32>, Rgba)> = Vec::with_capacity(stop_parts.len());
    for part in stop_parts {
        let p = part.trim();
        let (color_str, pos_str) = split_stop_token(p);
        let color = parse_color(color_str)?;
        let pos = match pos_str {
            Some(s) => Some(parse_stop_position(s)?),
            None => None,
        };
        raw_stops.push((pos, color));
    }

    let count = raw_stops.len();
    let mut stops = Vec::with_capacity(count);
    for (i, (pos, color)) in raw_stops.into_iter().enumerate() {
        let offset = pos.unwrap_or_else(|| {
            if count <= 1 {
                0.0
            } else {
                i as f32 / (count - 1) as f32
            }
        });
        stops.push(GradientStop { offset, color });
    }

    Some(PaintFill::LinearGradient { angle_deg, stops })
}

fn parse_stop_position(token: &str) -> Option<f32> {
    if let Some(pct) = token.strip_suffix('%') {
        let v = pct.trim().parse::<f32>().ok()?;
        if !v.is_finite() {
            return None;
        }
        Some((v / 100.0).clamp(0.0, 1.0))
    } else {
        let v = token.trim().parse::<f32>().ok()?;
        if !v.is_finite() {
            return None;
        }
        Some(v.clamp(0.0, 1.0))
    }
}

fn parse_gradient_angle(token: &str) -> Option<f32> {
    let t = token.trim().to_ascii_lowercase();
    if let Some(d) = t.strip_suffix("deg") {
        return finite(d.trim().parse::<f32>().ok()?);
    }
    if let Some(turn) = t.strip_suffix("turn") {
        return finite(turn.trim().parse::<f32>().ok()? * 360.0);
    }
    if let Some(rad) = t.strip_suffix("rad") {
        return finite(rad.trim().parse::<f32>().ok()?.to_degrees());
    }
    match t.as_str() {
        "to top" => Some(0.0),
        "to top right" | "to right top" => Some(45.0),
        "to right" => Some(90.0),
        "to bottom right" | "to right bottom" => Some(135.0),
        "to bottom" => Some(180.0),
        "to bottom left" | "to left bottom" => Some(225.0),
        "to left" => Some(270.0),
        "to top left" | "to left top" => Some(315.0),
        _ => None,
    }
}

fn finite(v: f32) -> Option<f32> {
    if v.is_finite() { Some(v) } else { None }
}

fn split_stop_token(token: &str) -> (&str, Option<&str>) {
    let mut depth = 0i32;
    let mut last_space = None;
    for (i, ch) in token.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth = (depth - 1).max(0),
            ' ' | '\t' if depth == 0 => last_space = Some(i),
            _ => {}
        }
    }
    if let Some(idx) = last_space {
        let left = token[..idx].trim();
        let right = token[idx..].trim();
        let is_number = right
            .parse::<f32>()
            .map(|v| v.is_finite())
            .unwrap_or(false);
        if right.ends_with('%') || is_number {
            return (left, Some(right));
        }
    }
    (token.trim(), None)
}

fn split_top_level_commas(input: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut start = 0usize;
    for (i, ch) in input.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth = (depth - 1).max(0),
            ',' if depth == 0 => {
                parts.push(input[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    let tail = input[start..].trim();
    if !tail.is_empty() {
        parts.push(tail);
    }
    parts
}

pub fn parse_color(input: &str) -> Option<Rgba> {
    let s = input.trim();
    if s.is_empty() {
        return None;
    }
    if let Some(hex) = s.strip_prefix('#') {
        return parse_hex_color(hex);
    }
    let lower = s.to_ascii_lowercase();
    if let Some(inner) = lower
        .strip_prefix("rgba(")
        .and_then(|v| v.strip_suffix(')'))
    {
        let parts: Vec<_> = inner.split(',').map(|p| p.trim()).collect();
        if parts.len() == 4 {
            let r = parse_channel(parts[0])?;
            let g = parse_channel(parts[1])?;
            let b = parse_channel(parts[2])?;
            let a = parse_alpha(parts[3])?;
            return Some(Rgba { r, g, b, a });
        }
    }
    if let Some(inner) = lower
        .strip_prefix("rgb(")
        .and_then(|v| v.strip_suffix(')'))
    {
        let parts: Vec<_> = inner.split(',').map(|p| p.trim()).collect();
        if parts.len() == 3 {
            let r = parse_channel(parts[0])?;
            let g = parse_channel(parts[1])?;
            let b = parse_channel(parts[2])?;
            return Some(Rgba { r, g, b, a: 1.0 });
        }
    }

    match lower.as_str() {
        "transparent" => Some(Rgba::TRANSPARENT),
        "black" => Some(Rgba::BLACK),
        "white" => Some(Rgba::WHITE),
        "red" => Some(rgba_u8(239, 68, 68, 255)),
        "green" => Some(rgba_u8(34, 197, 94, 255)),
        "emerald" => Some(rgba_u8(16, 185, 129, 255)),
        "blue" => Some(rgba_u8(59, 130, 246, 255)),
        "sky" => Some(rgba_u8(56, 189, 248, 255)),
        "cyan" => Some(rgba_u8(6, 182, 212, 255)),
        "indigo" => Some(rgba_u8(99, 102, 241, 255)),
        "violet" => Some(rgba_u8(139, 92, 246, 255)),
        "amber" => Some(rgba_u8(245, 158, 11, 255)),
        "yellow" => Some(rgba_u8(234, 179, 8, 255)),
        "rose" => Some(rgba_u8(244, 63, 94, 255)),
        "gray" | "grey" => Some(rgba_u8(107, 114, 128, 255)),
        "slate" => Some(rgba_u8(100, 116, 139, 255)),
        "zinc" => Some(rgba_u8(113, 113, 122, 255)),
        _ => None,
    }
}

fn rgba_u8(r: u8, g: u8, b: u8, a: u8) -> Rgba {
    Rgba {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a: a as f32 / 255.0,
    }
}

fn parse_channel(s: &str) -> Option<f32> {
    if let Some(pct) = s.strip_suffix('%') {
        return clamp_unit(pct.trim().parse::<f32>().ok()? / 100.0);
    }
    clamp_unit(s.parse::<f32>().ok()? / 255.0)
}

fn parse_alpha(s: &str) -> Option<f32> {
    if let Some(pct) = s.strip_suffix('%') {
        return clamp_unit(pct.trim().parse::<f32>().ok()? / 100.0);
    }
    clamp_unit(s.parse::<f32>().ok()?)
}

fn clamp_unit(v: f32) -> Option<f32> {
    if v.is_finite() {
        Some(v.clamp(0.0, 1.0))
    } else {
        None
    }
}

fn parse_hex_color(hex: &str) -> Option<Rgba> {
    let bytes = hex.as_bytes();
    match bytes.len() {
        3 => {
            let r = hex_nibble(bytes[0])? * 17;
            let g = hex_nibble(bytes[1])? * 17;
            let b = hex_nibble(bytes[2])? * 17;
            Some(rgba_u8(r, g, b, 255))
        }
        4 => {
            let r = hex_nibble(bytes[0])? * 17;
            let g = hex_nibble(bytes[1])? * 17;
            let b = hex_nibble(bytes[2])? * 17;
            let a = hex_nibble(bytes[3])? * 17;
            Some(rgba_u8(r, g, b, a))
        }
        6 => {
            let r = hex_pair(hex, 0)?;
            let g = hex_pair(hex, 2)?;
            let b = hex_pair(hex, 4)?;
            Some(rgba_u8(r, g, b, 255))
        }
        8 => {
            let r = hex_pair(hex, 0)?;
            let g = hex_pair(hex, 2)?;
            let b = hex_pair(hex, 4)?;
            let a = hex_pair(hex, 6)?;
            Some(rgba_u8(r, g, b, a))
        }
        _ => None,
    }
}

fn hex_pair(hex: &str, index: usize) -> Option<u8> {
    let bytes = hex.as_bytes();
    let hi = hex_nibble(*bytes.get(index)?)?;
    let lo = hex_nibble(*bytes.get(index + 1)?)?;
    Some(hi * 16 + lo)
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

pub fn parse_box_shadow(input: &str) -> Option<ShadowSpec> {
    let tokens = split_space_outside_parens(input.trim());
    if tokens.is_empty() {
        return None;
    }
    let mut numbers: Vec<f32> = Vec::new();
    let mut color = None;
    for tok in tokens {
        if let Some(c) = parse_color(tok) {
            if color.is_some() {
                return None;
            }
            color = Some(c);
        } else {
            let raw = tok.strip_suffix("px").unwrap_or(tok);
            let px = match raw.parse::<f32>().ok().filter(|v| v.is_finite()) {
                Some(v) => v,
                None => return None, // trailing garbage or NaN/Inf offset
            };
            if numbers.len() == 4 {
                return None; // more than dx, dy, blur, spread is unsupported
            }
            numbers.push(px);
        }
    }
    if numbers.len() < 2 {
        return None;
    }
    Some(ShadowSpec {
        offset_x: numbers[0],
        offset_y: numbers[1],
        blur: *numbers.get(2).unwrap_or(&8.0),
        color: color.unwrap_or(Rgba {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.4,
        }),
    })
}

fn split_space_outside_parens(input: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut start = None;
    for (i, ch) in input.char_indices() {
        match ch {
            '(' => {
                if start.is_none() {
                    start = Some(i);
                }
                depth += 1;
            }
            ')' => depth = (depth - 1).max(0),
            c if c.is_whitespace() && depth == 0 => {
                if let Some(s) = start.take() {
                    out.push(&input[s..i]);
                }
            }
            _ => {
                if start.is_none() {
                    start = Some(i);
                }
            }
        }
    }
    if let Some(s) = start {
        out.push(&input[s..]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_rgba_and_linear_gradient() {
        assert_eq!(parse_color("#fff"), Some(Rgba::WHITE));
        let grad = parse_paint("linear-gradient(180deg, #ffffff 20%, rgba(255,255,255,0.4) 100%)")
            .expect("gradient should parse");
        match grad {
            PaintFill::LinearGradient { angle_deg, stops } => {
                assert!((angle_deg - 180.0).abs() < 0.01);
                assert_eq!(stops.len(), 2);
                assert!((stops[0].offset - 0.2).abs() < 0.01);
                assert!((stops[1].color.a - 0.4).abs() < 0.01);
            }
            _ => panic!("expected linear gradient"),
        }
    }
}
