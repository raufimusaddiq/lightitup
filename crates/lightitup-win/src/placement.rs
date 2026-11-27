use lightitup_protocol::{Anchor, CoordSpec, MonitorInfo, MonitorTarget, Rect, WindowConfig};

/// Resolves a coordinate spec (`px` or percentage string like `"100%"` / `"-10%"`) against `span`.
pub fn resolve_coord(spec: &CoordSpec, span: f32) -> f32 {
    match spec {
        CoordSpec::Px(v) => *v,
        CoordSpec::Expr(raw) => {
            let trimmed = raw.trim();
            if let Some(pct) = trimmed.strip_suffix('%') {
                if let Ok(val) = pct.trim().parse::<f32>() {
                    return span * (val / 100.0);
                }
            }
            if let Some(px) = trimmed.strip_suffix("px") {
                if let Ok(val) = px.trim().parse::<f32>() {
                    return val;
                }
            }
            trimmed.parse::<f32>().unwrap_or(0.0)
        }
    }
}

/// Selects the target monitor for a widget window config, falling back to primary or first.
pub fn select_monitor<'a>(
    target: &MonitorTarget,
    monitors: &'a [MonitorInfo],
) -> Option<&'a MonitorInfo> {
    if monitors.is_empty() {
        return None;
    }
    match target {
        MonitorTarget::Index(idx) => monitors.get(*idx).or_else(|| primary_monitor(monitors)),
        MonitorTarget::Name(name) => {
            if name.eq_ignore_ascii_case("primary") || name.eq_ignore_ascii_case("all") {
                primary_monitor(monitors)
            } else {
                monitors
                    .iter()
                    .find(|m| m.id.eq_ignore_ascii_case(name) || m.name.eq_ignore_ascii_case(name))
                    .or_else(|| primary_monitor(monitors))
            }
        }
    }
}

fn primary_monitor(monitors: &[MonitorInfo]) -> Option<&MonitorInfo> {
    monitors
        .iter()
        .find(|m| m.is_primary)
        .or_else(|| monitors.first())
}

/// Computes the initial screen-space `Rect` for a widget from its `WindowConfig` and connected monitors.
pub fn resolve_widget_rect(
    config: &WindowConfig,
    width: i32,
    height: i32,
    monitors: &[MonitorInfo],
) -> Rect {
    let w = width.max(1);
    let h = height.max(1);

    let fallback = Rect {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };
    let area = select_monitor(&config.monitor, monitors)
        .map(|m| &m.work_area)
        .unwrap_or(&fallback);

    let (anchor_x, anchor_y) = match config.anchor {
        Anchor::TopLeft => (area.x as f32, area.y as f32),
        Anchor::Top => (area.x as f32 + area.width as f32 * 0.5, area.y as f32),
        Anchor::TopRight => (area.x as f32 + area.width as f32, area.y as f32),
        Anchor::Left => (area.x as f32, area.y as f32 + area.height as f32 * 0.5),
        Anchor::Center => (
            area.x as f32 + area.width as f32 * 0.5,
            area.y as f32 + area.height as f32 * 0.5,
        ),
        Anchor::Right => (
            area.x as f32 + area.width as f32,
            area.y as f32 + area.height as f32 * 0.5,
        ),
        Anchor::BottomLeft => (area.x as f32, area.y as f32 + area.height as f32),
        Anchor::Bottom => (
            area.x as f32 + area.width as f32 * 0.5,
            area.y as f32 + area.height as f32,
        ),
        Anchor::BottomRight => (
            area.x as f32 + area.width as f32,
            area.y as f32 + area.height as f32,
        ),
    };

    let self_dx = resolve_coord(&config.self_anchor[0], w as f32);
    let self_dy = resolve_coord(&config.self_anchor[1], h as f32);
    let off_x = resolve_coord(&config.offset[0], area.width as f32);
    let off_y = resolve_coord(&config.offset[1], area.height as f32);

    let mut rect = Rect {
        x: (anchor_x - self_dx + off_x).round() as i32,
        y: (anchor_y - self_dy + off_y).round() as i32,
        width: w,
        height: h,
    };

    if config.keep_on_screen {
        rect = clamp_to_rect(rect, area);
    }

    rect
}

/// Clamps `rect` so it stays completely inside `bounds` (when `bounds` is at least as large).
pub fn clamp_to_rect(mut rect: Rect, bounds: &Rect) -> Rect {
    let max_x = bounds.x + (bounds.width - rect.width).max(0);
    let max_y = bounds.y + (bounds.height - rect.height).max(0);
    rect.x = rect.x.clamp(bounds.x, max_x);
    rect.y = rect.y.clamp(bounds.y, max_y);
    rect
}

/// Returns `true` if `target` refers to an actively connected monitor in `monitors`.
/// Used during `WM_DISPLAYCHANGE` hotplug handling to park widgets targeting disconnected
/// secondary displays until those displays return.
pub fn is_target_monitor_connected(target: &MonitorTarget, monitors: &[MonitorInfo]) -> bool {
    if monitors.is_empty() {
        return false;
    }
    match target {
        MonitorTarget::Index(idx) => *idx < monitors.len(),
        MonitorTarget::Name(name) => {
            if name.eq_ignore_ascii_case("primary") || name.eq_ignore_ascii_case("all") {
                true
            } else {
                monitors
                    .iter()
                    .any(|m| m.id.eq_ignore_ascii_case(name) || m.name.eq_ignore_ascii_case(name))
            }
        }
    }
}

/// Magnetically snaps `rect` to monitor work-area edges and sibling widget edges within `threshold` px.
pub fn snap_rect_to_edges(
    mut rect: Rect,
    work_area: &Rect,
    siblings: &[Rect],
    threshold: i32,
) -> Rect {
    let mut x_candidates = vec![work_area.x, work_area.x + work_area.width - rect.width];
    let mut y_candidates = vec![work_area.y, work_area.y + work_area.height - rect.height];

    for sib in siblings {
        x_candidates.push(sib.x);
        x_candidates.push(sib.x + sib.width);
        x_candidates.push(sib.x - rect.width);
        x_candidates.push(sib.x + sib.width - rect.width);

        y_candidates.push(sib.y);
        y_candidates.push(sib.y + sib.height);
        y_candidates.push(sib.y - rect.height);
        y_candidates.push(sib.y + sib.height - rect.height);
    }

    if let Some(best_x) = x_candidates
        .into_iter()
        .min_by_key(|&c| (rect.x - c).abs())
        && (rect.x - best_x).abs() <= threshold
    {
        rect.x = best_x;
    }

    if let Some(best_y) = y_candidates
        .into_iter()
        .min_by_key(|&c| (rect.y - c).abs())
        && (rect.y - best_y).abs() <= threshold
    {
        rect.y = best_y;
    }

    rect
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_monitor() -> MonitorInfo {
        MonitorInfo {
            index: 0,
            id: r"\\.\DISPLAY1".into(),
            name: r"\\.\DISPLAY1".into(),
            is_primary: true,
            bounds: Rect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            },
            work_area: Rect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1040,
            },
            dpi_x: 96,
            dpi_y: 96,
            scale_factor: 1.0,
        }
    }

    #[test]
    fn resolves_top_right_anchor_with_self_anchor_and_negative_offset() {
        let cfg = WindowConfig {
            width: 360.0,
            height: 176.0,
            anchor: Anchor::TopRight,
            self_anchor: [CoordSpec::Expr("100%".into()), CoordSpec::Expr("0%".into())],
            offset: [CoordSpec::Px(-28.0), CoordSpec::Px(28.0)],
            ..Default::default()
        };
        let rect = resolve_widget_rect(&cfg, 360, 176, &[sample_monitor()]);
        assert_eq!(rect.x, 1920 - 360 - 28);
        assert_eq!(rect.y, 28);
        assert_eq!(rect.width, 360);
        assert_eq!(rect.height, 176);
    }

    #[test]
    fn clamps_offscreen_position_when_keep_on_screen_enabled() {
        let cfg = WindowConfig {
            anchor: Anchor::TopLeft,
            offset: [CoordSpec::Px(-200.0), CoordSpec::Px(2000.0)],
            keep_on_screen: true,
            ..Default::default()
        };
        let rect = resolve_widget_rect(&cfg, 300, 120, &[sample_monitor()]);
        assert_eq!(rect.x, 0);
        assert_eq!(rect.y, 1040 - 120);
    }

    #[test]
    fn snaps_to_screen_and_sibling_edges() {
        let mon = sample_monitor();
        let sibling = Rect {
            x: 400,
            y: 100,
            width: 200,
            height: 150,
        };
        let candidate = Rect {
            x: 607,
            y: 106,
            width: 180,
            height: 120,
        };
        let snapped = snap_rect_to_edges(candidate, &mon.work_area, &[sibling], 12);
        assert_eq!(snapped.x, 600);
        assert_eq!(snapped.y, 100);
    }

    #[test]
    fn detects_monitor_disconnect_and_reconnect_for_hotplug_parking() {
        let mon1 = sample_monitor();
        let mut mon2 = sample_monitor();
        mon2.index = 1;
        mon2.is_primary = false;
        mon2.id = r"\\.\DISPLAY2".into();
        mon2.name = r"\\.\DISPLAY2".into();

        let target_sec = MonitorTarget::Name(r"\\.\DISPLAY2".into());
        assert!(is_target_monitor_connected(&target_sec, &[mon1.clone(), mon2.clone()]));
        assert!(!is_target_monitor_connected(&target_sec, &[mon1.clone()]));
        assert!(is_target_monitor_connected(&MonitorTarget::Name("primary".into()), &[mon1]));
    }
}
