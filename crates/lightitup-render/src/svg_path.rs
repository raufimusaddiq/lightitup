//! Pure-Rust SVG `d` path parser + Direct2D `ID2D1PathGeometry` builder.

use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D1_BEZIER_SEGMENT, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_BEGIN_HOLLOW,
    D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_QUADRATIC_BEZIER_SEGMENT, ID2D1Factory1, ID2D1PathGeometry,
};
use windows_numerics::Vector2;

use crate::RenderError;

#[derive(Debug, Clone, PartialEq)]
pub enum PathSegment {
    MoveTo(f32, f32),
    LineTo(f32, f32),
    CubicTo(f32, f32, f32, f32, f32, f32),
    QuadTo(f32, f32, f32, f32),
    Close,
}

#[derive(Debug, Clone)]
pub struct ParsedSvgPath {
    pub segments: Vec<PathSegment>,
    pub min_x: f32,
    pub min_y: f32,
    pub max_x: f32,
    pub max_y: f32,
}

/// Parses an SVG `d` path string into normalized segments and computes its tight bounding box.
pub fn parse_svg_path_data(d: &str) -> ParsedSvgPath {
    let tokens = tokenize_svg_path(d);
    let mut segments = Vec::new();
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;

    let mut track = |x: f32, y: f32| {
        if x.is_finite() && y.is_finite() {
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
    };

    let mut cx = 0.0f32;
    let mut cy = 0.0f32;
    let mut sx = 0.0f32;
    let mut sy = 0.0f32;
    // Second control point of the previous cubic and control point of the
    // previous quadratic, kept so `S`/`s` and `T`/`t` can reflect them.
    let mut cubic_ctrl2 = (0.0f32, 0.0f32);
    let mut quad_ctrl = (0.0f32, 0.0f32);
    let mut prev_cmd = '\0';
    let mut cmd = '\0';
    let mut i = 0usize;

    while i < tokens.len() {
        if let Some(c) = tokens[i].chars().next().filter(|c| c.is_ascii_alphabetic())
            && tokens[i].len() == 1
        {
            cmd = c;
            i += 1;
            if cmd == 'Z' || cmd == 'z' {
                segments.push(PathSegment::Close);
                cx = sx;
                cy = sy;
                // A close is not a cubic/quadratic, so a following S/T must
                // reflect the current point, not the pre-close control point.
                prev_cmd = cmd;
                continue;
            }
        }

        let need = match cmd {
            'M' | 'm' | 'L' | 'l' | 'T' | 't' => 2,
            'H' | 'h' | 'V' | 'v' => 1,
            'C' | 'c' => 6,
            'S' | 's' | 'Q' | 'q' => 4,
            'Z' | 'z' => 0,
            _ => {
                i += 1;
                continue;
            }
        };

        if need == 0 || i + need > tokens.len() {
            break;
        }

        let mut nums = [0.0f32; 6];
        let mut ok = true;
        for j in 0..need {
            if let Ok(v) = tokens[i + j].parse::<f32>() {
                nums[j] = v;
            } else {
                ok = false;
                break;
            }
        }
        if !ok {
            i += 1;
            continue;
        }
        i += need;

        let this_cmd = cmd;
        match cmd {
            'M' | 'm' => {
                let nx = if cmd == 'm' { cx + nums[0] } else { nums[0] };
                let ny = if cmd == 'm' { cy + nums[1] } else { nums[1] };
                cx = nx;
                cy = ny;
                sx = nx;
                sy = ny;
                track(cx, cy);
                segments.push(PathSegment::MoveTo(cx, cy));
                // Implicit subsequent coordinate pairs after MoveTo act as LineTo in SVG spec.
                cmd = if cmd == 'm' { 'l' } else { 'L' };
            }
            'L' | 'l' => {
                let nx = if cmd == 'l' { cx + nums[0] } else { nums[0] };
                let ny = if cmd == 'l' { cy + nums[1] } else { nums[1] };
                cx = nx;
                cy = ny;
                track(cx, cy);
                segments.push(PathSegment::LineTo(cx, cy));
            }
            'H' | 'h' => {
                let nx = if cmd == 'h' { cx + nums[0] } else { nums[0] };
                cx = nx;
                track(cx, cy);
                segments.push(PathSegment::LineTo(cx, cy));
            }
            'V' | 'v' => {
                let ny = if cmd == 'v' { cy + nums[0] } else { nums[0] };
                cy = ny;
                track(cx, cy);
                segments.push(PathSegment::LineTo(cx, cy));
            }
            'C' | 'c' => {
                let rel = cmd == 'c';
                let (x1, y1) = (
                    if rel { cx + nums[0] } else { nums[0] },
                    if rel { cy + nums[1] } else { nums[1] },
                );
                let (x2, y2) = (
                    if rel { cx + nums[2] } else { nums[2] },
                    if rel { cy + nums[3] } else { nums[3] },
                );
                let (nx, ny) = (
                    if rel { cx + nums[4] } else { nums[4] },
                    if rel { cy + nums[5] } else { nums[5] },
                );
                track(x1, y1);
                track(x2, y2);
                track(nx, ny);
                cx = nx;
                cy = ny;
                cubic_ctrl2 = (x2, y2);
                segments.push(PathSegment::CubicTo(x1, y1, x2, y2, cx, cy));
            }
            'S' | 's' => {
                let rel = cmd == 's';
                let (x2, y2) = (
                    if rel { cx + nums[0] } else { nums[0] },
                    if rel { cy + nums[1] } else { nums[1] },
                );
                let (nx, ny) = (
                    if rel { cx + nums[2] } else { nums[2] },
                    if rel { cy + nums[3] } else { nums[3] },
                );
                // Reflect the previous cubic's second control point when the
                // immediately preceding command was cubic, else reuse the
                // current point (SVG smooth-curve rule).
                let (x1, y1) = match prev_cmd {
                    'C' | 'c' | 'S' | 's' => (2.0 * cx - cubic_ctrl2.0, 2.0 * cy - cubic_ctrl2.1),
                    _ => (cx, cy),
                };
                track(x1, y1);
                track(x2, y2);
                track(nx, ny);
                cx = nx;
                cy = ny;
                cubic_ctrl2 = (x2, y2);
                segments.push(PathSegment::CubicTo(x1, y1, x2, y2, cx, cy));
            }
            'Q' | 'q' => {
                let rel = cmd == 'q';
                let (x1, y1) = (
                    if rel { cx + nums[0] } else { nums[0] },
                    if rel { cy + nums[1] } else { nums[1] },
                );
                let (nx, ny) = (
                    if rel { cx + nums[2] } else { nums[2] },
                    if rel { cy + nums[3] } else { nums[3] },
                );
                track(x1, y1);
                track(nx, ny);
                cx = nx;
                cy = ny;
                quad_ctrl = (x1, y1);
                segments.push(PathSegment::QuadTo(x1, y1, cx, cy));
            }
            'T' | 't' => {
                let rel = cmd == 't';
                let (nx, ny) = (
                    if rel { cx + nums[0] } else { nums[0] },
                    if rel { cy + nums[1] } else { nums[1] },
                );
                // Reflect the previous quadratic control point when the
                // immediately preceding command was quadratic, else use the
                // current point.
                let (x1, y1) = match prev_cmd {
                    'Q' | 'q' | 'T' | 't' => (2.0 * cx - quad_ctrl.0, 2.0 * cy - quad_ctrl.1),
                    _ => (cx, cy),
                };
                track(x1, y1);
                track(nx, ny);
                cx = nx;
                cy = ny;
                quad_ctrl = (x1, y1);
                segments.push(PathSegment::QuadTo(x1, y1, cx, cy));
            }
            _ => {}
        }
        prev_cmd = this_cmd;
    }

    if !min_x.is_finite() {
        min_x = 0.0;
        min_y = 0.0;
        max_x = 1.0;
        max_y = 1.0;
    }

    ParsedSvgPath {
        segments,
        min_x,
        min_y,
        max_x,
        max_y,
    }
}

/// Builds a Direct2D `ID2D1PathGeometry` fitted inside `dest_rect` with aspect preservation.
pub fn build_d2d_svg_geometry(
    factory: &ID2D1Factory1,
    d: &str,
    dest_rect: D2D_RECT_F,
    filled: bool,
) -> Result<Option<ID2D1PathGeometry>, RenderError> {
    let parsed = parse_svg_path_data(d);
    if parsed.segments.is_empty() {
        return Ok(None);
    }

    let src_w = (parsed.max_x - parsed.min_x).max(1.0);
    let src_h = (parsed.max_y - parsed.min_y).max(1.0);
    let dst_w = (dest_rect.right - dest_rect.left).max(1.0);
    let dst_h = (dest_rect.bottom - dest_rect.top).max(1.0);

    let scale = (dst_w / src_w).min(dst_h / src_h);
    let ox = dest_rect.left + (dst_w - src_w * scale) * 0.5 - parsed.min_x * scale;
    let oy = dest_rect.top + (dst_h - src_h * scale) * 0.5 - parsed.min_y * scale;
    let pt = |x: f32, y: f32| Vector2 {
        X: ox + x * scale,
        Y: oy + y * scale,
    };

    let geom = unsafe { factory.CreatePathGeometry()? };
    let sink = unsafe { geom.Open()? };
    let mut figure_open = false;

    for seg in &parsed.segments {
        match *seg {
            PathSegment::MoveTo(x, y) => {
                if figure_open {
                    unsafe { sink.EndFigure(D2D1_FIGURE_END_OPEN) };
                }
                let begin = if filled {
                    D2D1_FIGURE_BEGIN_FILLED
                } else {
                    D2D1_FIGURE_BEGIN_HOLLOW
                };
                unsafe { sink.BeginFigure(pt(x, y), begin) };
                figure_open = true;
            }
            PathSegment::LineTo(x, y) => {
                if figure_open {
                    unsafe { sink.AddLine(pt(x, y)) };
                }
            }
            PathSegment::CubicTo(x1, y1, x2, y2, x, y) => {
                if figure_open {
                    unsafe {
                        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                            point1: pt(x1, y1),
                            point2: pt(x2, y2),
                            point3: pt(x, y),
                        });
                    }
                }
            }
            PathSegment::QuadTo(x1, y1, x, y) => {
                if figure_open {
                    unsafe {
                        sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                            point1: pt(x1, y1),
                            point2: pt(x, y),
                        });
                    }
                }
            }
            PathSegment::Close => {
                if figure_open {
                    unsafe { sink.EndFigure(D2D1_FIGURE_END_CLOSED) };
                    figure_open = false;
                }
            }
        }
    }

    if figure_open {
        unsafe { sink.EndFigure(D2D1_FIGURE_END_OPEN) };
    }
    unsafe { sink.Close()? };
    Ok(Some(geom.into()))
}

fn tokenize_svg_path(d: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let chars: Vec<char> = d.chars().collect();
    let mut i = 0usize;

    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_whitespace() || c == ',' {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            i += 1;
        } else if c.is_ascii_alphabetic() && c != 'e' && c != 'E' {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            out.push(c.to_string());
            i += 1;
        } else if c == '.' && cur.contains('.') {
            // Adjacent decimals such as `1.5.5` are two numbers (`1.5`, `.5`).
            out.push(std::mem::take(&mut cur));
            cur.push(c);
            i += 1;
        } else if (c == '-' || c == '+')
            && !cur.is_empty()
            && !cur.ends_with('e')
            && !cur.ends_with('E')
        {
            // Sign-separated numbers such as `1+2` or `1-2` are two numbers;
            // a sign directly after `e`/`E` still belongs to the exponent.
            out.push(std::mem::take(&mut cur));
            cur.push(c);
            i += 1;
        } else {
            cur.push(c);
            i += 1;
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_triangle_svg_path_with_relative_and_close_commands() {
        let p = parse_svg_path_data("M 0 0 L 20 0 l -10 20 Z");
        assert_eq!(
            p.segments,
            vec![
                PathSegment::MoveTo(0.0, 0.0),
                PathSegment::LineTo(20.0, 0.0),
                PathSegment::LineTo(10.0, 20.0),
                PathSegment::Close,
            ]
        );
        assert_eq!(p.min_x, 0.0);
        assert_eq!(p.max_x, 20.0);
        assert_eq!(p.min_y, 0.0);
        assert_eq!(p.max_y, 20.0);
    }
}
