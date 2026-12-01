use lightitup_protocol::{FontWeightSpec, ScalarOrPx, StyleProps, WidgetNode};

use crate::color::{Rgba, parse_color};

/// Resolves a node's effective `StyleProps`: `className` utilities first, overridden by inline `style`,
/// plus optional interactive hover/active states.
pub fn resolve_node_style(node: &WidgetNode, hovered: bool, active: bool) -> StyleProps {
    let mut style = match &node.class_name {
        Some(cls) => parse_class_list(cls),
        None => StyleProps::default(),
    };
    style = merge_styles(&style, &node.style);
    if hovered && let Some(hover) = &style.hover {
        style = merge_styles(&style, hover);
    }
    if active && let Some(act) = &style.active {
        style = merge_styles(&style, act);
    }
    style
}

/// Merges `overlay` onto `base` (any `Some` field in `overlay` replaces `base`).
pub fn merge_styles(base: &StyleProps, overlay: &StyleProps) -> StyleProps {
    StyleProps {
        display: overlay.display.clone().or_else(|| base.display.clone()),
        flex_direction: overlay
            .flex_direction
            .clone()
            .or_else(|| base.flex_direction.clone()),
        flex_wrap: overlay.flex_wrap.clone().or_else(|| base.flex_wrap.clone()),
        align_items: overlay
            .align_items
            .clone()
            .or_else(|| base.align_items.clone()),
        align_self: overlay.align_self.clone().or_else(|| base.align_self.clone()),
        justify_content: overlay
            .justify_content
            .clone()
            .or_else(|| base.justify_content.clone()),
        gap: overlay.gap.clone().or_else(|| base.gap.clone()),
        row_gap: overlay.row_gap.clone().or_else(|| base.row_gap.clone()),
        column_gap: overlay.column_gap.clone().or_else(|| base.column_gap.clone()),
        padding: overlay.padding.clone().or_else(|| base.padding.clone()),
        padding_top: overlay.padding_top.clone().or_else(|| base.padding_top.clone()),
        padding_right: overlay
            .padding_right
            .clone()
            .or_else(|| base.padding_right.clone()),
        padding_bottom: overlay
            .padding_bottom
            .clone()
            .or_else(|| base.padding_bottom.clone()),
        padding_left: overlay
            .padding_left
            .clone()
            .or_else(|| base.padding_left.clone()),
        margin: overlay.margin.clone().or_else(|| base.margin.clone()),
        margin_top: overlay.margin_top.clone().or_else(|| base.margin_top.clone()),
        margin_right: overlay
            .margin_right
            .clone()
            .or_else(|| base.margin_right.clone()),
        margin_bottom: overlay
            .margin_bottom
            .clone()
            .or_else(|| base.margin_bottom.clone()),
        margin_left: overlay.margin_left.clone().or_else(|| base.margin_left.clone()),
        width: overlay.width.clone().or_else(|| base.width.clone()),
        height: overlay.height.clone().or_else(|| base.height.clone()),
        min_width: overlay.min_width.clone().or_else(|| base.min_width.clone()),
        max_width: overlay.max_width.clone().or_else(|| base.max_width.clone()),
        min_height: overlay.min_height.clone().or_else(|| base.min_height.clone()),
        max_height: overlay.max_height.clone().or_else(|| base.max_height.clone()),
        flex_grow: overlay.flex_grow.or(base.flex_grow),
        flex_shrink: overlay.flex_shrink.or(base.flex_shrink),
        flex_basis: overlay.flex_basis.clone().or_else(|| base.flex_basis.clone()),
        grid_template_columns: overlay
            .grid_template_columns
            .clone()
            .or_else(|| base.grid_template_columns.clone()),
        position: overlay.position.clone().or_else(|| base.position.clone()),
        top: overlay.top.clone().or_else(|| base.top.clone()),
        right: overlay.right.clone().or_else(|| base.right.clone()),
        bottom: overlay.bottom.clone().or_else(|| base.bottom.clone()),
        left: overlay.left.clone().or_else(|| base.left.clone()),
        background: overlay.background.clone().or_else(|| base.background.clone()),
        color: overlay.color.clone().or_else(|| base.color.clone()),
        font_family: overlay
            .font_family
            .clone()
            .or_else(|| base.font_family.clone()),
        font_size: overlay.font_size.or(base.font_size),
        font_weight: overlay
            .font_weight
            .clone()
            .or_else(|| base.font_weight.clone()),
        letter_spacing: overlay.letter_spacing.or(base.letter_spacing),
        line_height: overlay.line_height.or(base.line_height),
        text_align: overlay.text_align.clone().or_else(|| base.text_align.clone()),
        max_lines: overlay.max_lines.or(base.max_lines),
        font_variant: overlay
            .font_variant
            .clone()
            .or_else(|| base.font_variant.clone()),
        border_radius: overlay.border_radius.or(base.border_radius),
        border_width: overlay.border_width.or(base.border_width),
        border_color: overlay
            .border_color
            .clone()
            .or_else(|| base.border_color.clone()),
        box_shadow: overlay.box_shadow.clone().or_else(|| base.box_shadow.clone()),
        text_shadow: overlay
            .text_shadow
            .clone()
            .or_else(|| base.text_shadow.clone()),
        opacity: overlay.opacity.or(base.opacity),
        backdrop_blur: overlay
            .backdrop_blur
            .clone()
            .or_else(|| base.backdrop_blur.clone()),
        overflow: overlay.overflow.clone().or_else(|| base.overflow.clone()),
        transform: overlay.transform.clone().or_else(|| base.transform.clone()),
        hover: match (&base.hover, &overlay.hover) {
            (Some(b), Some(o)) => Some(Box::new(merge_styles(b, o))),
            (None, Some(o)) => Some(o.clone()),
            (Some(b), None) => Some(b.clone()),
            (None, None) => None,
        },
        active: match (&base.active, &overlay.active) {
            (Some(b), Some(o)) => Some(Box::new(merge_styles(b, o))),
            (None, Some(o)) => Some(o.clone()),
            (Some(b), None) => Some(b.clone()),
            (None, None) => None,
        },
        transition: overlay.transition.clone().or_else(|| base.transition.clone()),
    }
}

/// Lightweight built-in Tailwind-style utility parser (zero Node/build-tool dependency).
pub fn parse_class_list(class_name: &str) -> StyleProps {
    let mut style = StyleProps::default();
    for raw_tok in class_name.split_whitespace() {
        if let Some(rest) = raw_tok.strip_prefix("hover:") {
            let sub = parse_class_list(rest);
            let merged = match &style.hover {
                Some(prev) => merge_styles(prev, &sub),
                None => sub,
            };
            style.hover = Some(Box::new(merged));
            continue;
        }
        if let Some(rest) = raw_tok.strip_prefix("active:") {
            let sub = parse_class_list(rest);
            let merged = match &style.active {
                Some(prev) => merge_styles(prev, &sub),
                None => sub,
            };
            style.active = Some(Box::new(merged));
            continue;
        }
        apply_utility(&mut style, raw_tok);
    }
    style
}

fn apply_utility(s: &mut StyleProps, tok: &str) {
    match tok {
        "flex" => s.display = Some("flex".into()),
        "grid" => s.display = Some("grid".into()),
        "hidden" => s.display = Some("none".into()),
        "flex-row" => s.flex_direction = Some("row".into()),
        "flex-col" => s.flex_direction = Some("column".into()),
        "flex-wrap" => s.flex_wrap = Some("wrap".into()),
        "flex-nowrap" => s.flex_wrap = Some("nowrap".into()),
        "flex-1" => {
            s.flex_grow = Some(1.0);
            s.flex_shrink = Some(1.0);
            s.flex_basis = Some(ScalarOrPx::Px(0.0));
        }
        "grow" => s.flex_grow = Some(1.0),
        "grow-0" => s.flex_grow = Some(0.0),
        "shrink" => s.flex_shrink = Some(1.0),
        "shrink-0" => s.flex_shrink = Some(0.0),
        "items-start" => s.align_items = Some("flex-start".into()),
        "items-center" => s.align_items = Some("center".into()),
        "items-end" => s.align_items = Some("flex-end".into()),
        "items-stretch" => s.align_items = Some("stretch".into()),
        "justify-start" => s.justify_content = Some("flex-start".into()),
        "justify-center" => s.justify_content = Some("center".into()),
        "justify-end" => s.justify_content = Some("flex-end".into()),
        "justify-between" => s.justify_content = Some("space-between".into()),
        "justify-around" => s.justify_content = Some("space-around".into()),
        "justify-evenly" => s.justify_content = Some("space-evenly".into()),
        "relative" => s.position = Some("relative".into()),
        "absolute" => s.position = Some("absolute".into()),
        "w-full" => s.width = Some(ScalarOrPx::Text("100%".into())),
        "h-full" => s.height = Some(ScalarOrPx::Text("100%".into())),
        "min-w-0" => s.min_width = Some(ScalarOrPx::Px(0.0)),
        "min-h-0" => s.min_height = Some(ScalarOrPx::Px(0.0)),
        "overflow-hidden" => s.overflow = Some("hidden".into()),
        "overflow-visible" => s.overflow = Some("visible".into()),
        "tabular-nums" => s.font_variant = Some("tabular-nums".into()),
        "truncate" => s.max_lines = Some(1),
        "text-left" => s.text_align = Some("left".into()),
        "text-center" => s.text_align = Some("center".into()),
        "text-right" => s.text_align = Some("right".into()),
        "font-thin" => s.font_weight = Some(FontWeightSpec::Numeric(100)),
        "font-extralight" => s.font_weight = Some(FontWeightSpec::Numeric(200)),
        "font-light" => s.font_weight = Some(FontWeightSpec::Numeric(300)),
        "font-normal" => s.font_weight = Some(FontWeightSpec::Numeric(400)),
        "font-medium" => s.font_weight = Some(FontWeightSpec::Numeric(500)),
        "font-semibold" => s.font_weight = Some(FontWeightSpec::Numeric(600)),
        "font-bold" => s.font_weight = Some(FontWeightSpec::Numeric(700)),
        "font-extrabold" => s.font_weight = Some(FontWeightSpec::Numeric(800)),
        "tracking-tight" => s.letter_spacing = Some(-0.5),
        "tracking-normal" => s.letter_spacing = Some(0.0),
        "tracking-wide" => s.letter_spacing = Some(0.8),
        "tracking-wider" => s.letter_spacing = Some(1.6),
        "tracking-widest" => s.letter_spacing = Some(3.0),
        "rounded-none" => s.border_radius = Some(0.0),
        "rounded-sm" => s.border_radius = Some(4.0),
        "rounded" | "rounded-md" => s.border_radius = Some(6.0),
        "rounded-lg" => s.border_radius = Some(8.0),
        "rounded-xl" => s.border_radius = Some(12.0),
        "rounded-2xl" => s.border_radius = Some(16.0),
        "rounded-3xl" => s.border_radius = Some(24.0),
        "rounded-full" => s.border_radius = Some(9999.0),
        "border" => s.border_width = Some(1.0),
        "text-xs" => s.font_size = Some(12.0),
        "text-sm" => s.font_size = Some(14.0),
        "text-base" => s.font_size = Some(16.0),
        "text-lg" => s.font_size = Some(18.0),
        "text-xl" => s.font_size = Some(20.0),
        "text-2xl" => s.font_size = Some(24.0),
        "text-3xl" => s.font_size = Some(30.0),
        "text-4xl" => s.font_size = Some(36.0),
        _ => apply_parametric_utility(s, tok),
    }
}

fn apply_parametric_utility(s: &mut StyleProps, tok: &str) {
    if let Some(v) = tok.strip_prefix("gap-").and_then(parse_spacing_token) {
        s.gap = Some(ScalarOrPx::Px(v));
    } else if let Some(v) = tok.strip_prefix("p-").and_then(parse_spacing_token) {
        s.padding_top = Some(ScalarOrPx::Px(v));
        s.padding_right = Some(ScalarOrPx::Px(v));
        s.padding_bottom = Some(ScalarOrPx::Px(v));
        s.padding_left = Some(ScalarOrPx::Px(v));
    } else if let Some(v) = tok.strip_prefix("px-").and_then(parse_spacing_token) {
        s.padding_left = Some(ScalarOrPx::Px(v));
        s.padding_right = Some(ScalarOrPx::Px(v));
    } else if let Some(v) = tok.strip_prefix("py-").and_then(parse_spacing_token) {
        s.padding_top = Some(ScalarOrPx::Px(v));
        s.padding_bottom = Some(ScalarOrPx::Px(v));
    } else if let Some(v) = tok.strip_prefix("pt-").and_then(parse_spacing_token) {
        s.padding_top = Some(ScalarOrPx::Px(v));
    } else if let Some(v) = tok.strip_prefix("pr-").and_then(parse_spacing_token) {
        s.padding_right = Some(ScalarOrPx::Px(v));
    } else if let Some(v) = tok.strip_prefix("pb-").and_then(parse_spacing_token) {
        s.padding_bottom = Some(ScalarOrPx::Px(v));
    } else if let Some(v) = tok.strip_prefix("pl-").and_then(parse_spacing_token) {
        s.padding_left = Some(ScalarOrPx::Px(v));
    } else if let Some(v) = tok.strip_prefix("m-").and_then(parse_spacing_token) {
        s.margin_top = Some(ScalarOrPx::Px(v));
        s.margin_right = Some(ScalarOrPx::Px(v));
        s.margin_bottom = Some(ScalarOrPx::Px(v));
        s.margin_left = Some(ScalarOrPx::Px(v));
    } else if let Some(v) = tok.strip_prefix("mx-").and_then(parse_spacing_token) {
        s.margin_left = Some(ScalarOrPx::Px(v));
        s.margin_right = Some(ScalarOrPx::Px(v));
    } else if let Some(v) = tok.strip_prefix("my-").and_then(parse_spacing_token) {
        s.margin_top = Some(ScalarOrPx::Px(v));
        s.margin_bottom = Some(ScalarOrPx::Px(v));
    } else if let Some(v) = tok.strip_prefix("w-").and_then(parse_size_token) {
        s.width = Some(v);
    } else if let Some(v) = tok.strip_prefix("h-").and_then(parse_size_token) {
        s.height = Some(v);
    } else if let Some(cols) = tok.strip_prefix("grid-cols-").and_then(|n| n.parse::<u16>().ok())
    {
        s.grid_template_columns = Some(format!("repeat({cols}, minmax(0, 1fr))"));
    } else if let Some(r) = tok.strip_prefix("rounded-").and_then(parse_bracket_px) {
        s.border_radius = Some(r);
    } else if let Some(t) = tok.strip_prefix("tracking-").and_then(parse_bracket_px) {
        s.letter_spacing = Some(t);
    } else if let Some(op) = tok
        .strip_prefix("opacity-")
        .and_then(|v| v.parse::<f32>().ok())
        .filter(|v| v.is_finite())
    {
        s.opacity = Some((op / 100.0).clamp(0.0, 1.0));
    } else if let Some(c) = tok.strip_prefix("bg-").and_then(parse_utility_color) {
        s.background = Some(c);
    } else if let Some(rest) = tok.strip_prefix("text-") {
        if let Some(px) = parse_bracket_px(rest) {
            s.font_size = Some(px);
        } else if let Some(c) = parse_utility_color(rest) {
            s.color = Some(c);
        }
    } else if let Some(rest) = tok.strip_prefix("border-") {
        if let Some(w) = parse_bracket_px(rest).or_else(|| {
            rest.parse::<f32>().ok().filter(|v| v.is_finite())
        }) {
            s.border_width = Some(w);
        } else if let Some(c) = parse_utility_color(rest) {
            s.border_color = Some(c);
        }
    }
}

fn parse_spacing_token(raw: &str) -> Option<f32> {
    if let Some(px) = parse_bracket_px(raw) {
        return Some(px);
    }
    raw.parse::<f32>()
        .ok()
        .map(|n| n * 4.0)
        .filter(|n| n.is_finite())
}

fn parse_size_token(raw: &str) -> Option<ScalarOrPx> {
    if let Some(inner) = raw.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        if inner.ends_with('%') {
            return Some(ScalarOrPx::Text(inner.to_string()));
        }
        return inner
            .strip_suffix("px")
            .unwrap_or(inner)
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite())
            .map(ScalarOrPx::Px);
    }
    raw.parse::<f32>()
        .ok()
        .map(|n| n * 4.0)
        .filter(|n| n.is_finite())
        .map(ScalarOrPx::Px)
}

fn parse_bracket_px(raw: &str) -> Option<f32> {
    let inner = raw.strip_prefix('[')?.strip_suffix(']')?;
    inner
        .strip_suffix("px")
        .unwrap_or(inner)
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite())
}

fn parse_utility_color(raw: &str) -> Option<String> {
    let (base, alpha) = match raw.split_once('/') {
        Some((b, a)) => match a.parse::<f32>() {
            Ok(v) if v.is_finite() => (b, Some((v / 100.0).clamp(0.0, 1.0))),
            _ => return None, // malformed or NaN/Inf alpha slash
        },
        None => (raw, None),
    };

    let color_str = if let Some(inner) = base.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        inner
    } else {
        base
    };

    let mut rgba: Rgba = parse_color(color_str)?;
    if let Some(a) = alpha {
        rgba = rgba.with_alpha(a);
    }
    Some(format!(
        "rgba({},{},{},{})",
        (rgba.r * 255.0).round() as u8,
        (rgba.g * 255.0).round() as u8,
        (rgba.b * 255.0).round() as u8,
        rgba.a
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_utility_classes_and_hover_override() {
        let node = WidgetNode {
            class_name: Some(
                "flex flex-col gap-2 p-4 rounded-2xl bg-black/60 border border-white/15 hover:bg-white/10"
                    .into(),
            ),
            style: StyleProps {
                gap: Some(ScalarOrPx::Px(12.0)),
                ..Default::default()
            },
            ..Default::default()
        };

        let base = resolve_node_style(&node, false, false);
        assert_eq!(base.display.as_deref(), Some("flex"));
        assert_eq!(base.flex_direction.as_deref(), Some("column"));
        assert_eq!(base.gap, Some(ScalarOrPx::Px(12.0))); // inline style overrides className
        assert_eq!(base.border_radius, Some(16.0));
        assert_eq!(base.border_width, Some(1.0));
        assert_eq!(base.background.as_deref(), Some("rgba(0,0,0,0.6)"));

        let hovered = resolve_node_style(&node, true, false);
        assert_eq!(
            hovered.background.as_deref(),
            Some("rgba(255,255,255,0.1)")
        );
    }
}
