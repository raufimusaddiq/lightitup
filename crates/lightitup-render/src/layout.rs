use lightitup_protocol::{
    LayoutNodeReport, LayoutTreeReport, NodeKind, ScalarOrPx, SpacingSpec, StyleProps, WidgetNode,
};
use taffy::geometry::Point;
use taffy::prelude::*;
use taffy::style::Overflow;
use taffy::{LayoutInput, compute_leaf_layout};

use crate::RenderError;
use crate::style_parser::resolve_node_style;

pub trait TextMeasurer {
    fn measure_text(&self, text: &str, style: &StyleProps, max_width: Option<f32>) -> (f32, f32);
}

#[derive(Debug, Clone)]
pub struct ResolvedNode {
    pub index: usize,
    pub node: WidgetNode,
    pub style: StyleProps,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub children: Vec<usize>,
}

#[derive(Debug, Clone)]
pub struct ComputedLayout {
    pub width: f32,
    pub height: f32,
    pub root_idx: usize,
    pub nodes: Vec<ResolvedNode>,
    pub report: LayoutTreeReport,
}

#[derive(Debug, Clone)]
pub struct NodeHitRegion {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub key: Option<String>,
    pub interactive: bool,
    pub pickable: bool,
}

/// Active pointer interaction keys for resolving `_hover` and `_active` style overlays.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InteractionState {
    pub hovered_key: Option<String>,
    pub active_key: Option<String>,
}

impl ComputedLayout {
    /// Returns the root card's uniform corner radius (if set), used to clip live backdrop blur.
    pub fn root_corner_radius(&self) -> f32 {
        self.nodes
            .get(self.root_idx)
            .and_then(|n| n.style.border_radius)
            .unwrap_or(0.0)
            .max(0.0)
    }

    /// Extracts opaque visual and interactive node bounds in paint order for `WM_NCHITTEST`.
    pub fn extract_hit_regions(&self) -> Vec<NodeHitRegion> {
        let mut out = Vec::new();
        self.collect_hit_regions(self.root_idx, &mut out);
        out
    }

    fn collect_hit_regions(&self, idx: usize, out: &mut Vec<NodeHitRegion>) {
        let Some(node) = self.nodes.get(idx) else {
            return;
        };
        let pickable = matches!(node.node.kind, NodeKind::Canvas3d)
            && node
                .node
                .scene3d
                .as_ref()
                .is_some_and(|s| s.pickable);
        let interactive_3d = matches!(node.node.kind, NodeKind::Canvas3d)
            && node
                .node
                .scene3d
                .as_ref()
                .is_some_and(|s| s.orbit || s.pickable);
        let interactive = matches!(node.node.kind, NodeKind::Slider | NodeKind::TextInput)
            || interactive_3d
            || node.node.handlers.on_click.is_some()
            || node.node.handlers.on_wheel.is_some()
            || node.node.handlers.on_hover.is_some()
            || node.node.handlers.on_drag.is_some();

        let has_visual = match node.node.kind {
            NodeKind::Box => {
                node.style.background.is_some()
                    || node.style.border_color.is_some()
                    || node.style.backdrop_blur.is_some()
            }
            NodeKind::Text => node
                .node
                .text
                .as_deref()
                .map(|t| !t.is_empty())
                .unwrap_or(false),
            NodeKind::Canvas
            | NodeKind::Canvas3d
            | NodeKind::Svg
            | NodeKind::Image
            | NodeKind::Slider
            | NodeKind::TextInput => true,
        };

        let opacity = node.style.opacity.unwrap_or(1.0);
        if (interactive || (has_visual && opacity > 0.02)) && node.width > 0.0 && node.height > 0.0 {
            out.push(NodeHitRegion {
                x: node.x,
                y: node.y,
                width: node.width,
                height: node.height,
                key: node.node.key.clone(),
                interactive,
                pickable,
            });
        }

        for &child in &node.children {
            self.collect_hit_regions(child, out);
        }
    }
}

#[derive(Clone)]
struct MeasureCtx {
    node_idx: usize,
}

struct ArenaNode {
    node: WidgetNode,
    style: StyleProps,
    children: Vec<usize>,
}

pub fn compute_layout(
    root: &WidgetNode,
    viewport_width: f32,
    viewport_height: f32,
    measurer: &dyn TextMeasurer,
) -> Result<ComputedLayout, RenderError> {
    compute_layout_with_interaction(
        root,
        viewport_width,
        viewport_height,
        measurer,
        &InteractionState::default(),
    )
}

/// Computes Taffy Flexbox/Grid layout while merging `_hover` / `_active` styles for `interaction`.
pub fn compute_layout_with_interaction(
    root: &WidgetNode,
    viewport_width: f32,
    viewport_height: f32,
    measurer: &dyn TextMeasurer,
    interaction: &InteractionState,
) -> Result<ComputedLayout, RenderError> {
    let mut arena: Vec<ArenaNode> = Vec::new();
    let root_idx = collect_arena(root, None, &mut arena, interaction);

    let mut taffy: TaffyTree<MeasureCtx> = TaffyTree::new();
    let mut taffy_ids: Vec<NodeId> = Vec::with_capacity(arena.len());

    // Build leaf/container nodes bottom-up or create placeholders and attach children.
    for (idx, item) in arena.iter().enumerate() {
        let t_style = to_taffy_style(&item.node, &item.style);
        let id = taffy
            .new_leaf_with_context(t_style, MeasureCtx { node_idx: idx })
            .map_err(|e| RenderError::Layout(format!("{e:?}")))?;
        taffy_ids.push(id);
    }

    for (idx, item) in arena.iter().enumerate() {
        if !item.children.is_empty() {
            let child_ids: Vec<NodeId> = item.children.iter().map(|&c| taffy_ids[c]).collect();
            taffy
                .set_children(taffy_ids[idx], &child_ids)
                .map_err(|e| RenderError::Layout(format!("{e:?}")))?;
        }
    }

    let available = Size {
        width: AvailableSpace::Definite(viewport_width),
        height: AvailableSpace::Definite(viewport_height),
    };

    taffy
        .compute_layout_with_measure(
            taffy_ids[root_idx],
            available,
            |inputs: LayoutInput, _node_id, ctx, style| {
                compute_leaf_layout(
                    inputs,
                    style,
                    |_, _| 0.0,
                    |known, avail| {
                        let Some(c) = ctx else {
                            return known.unwrap_or(Size::ZERO);
                        };
                        let item = &arena[c.node_idx];
                        let intrinsic = match item.node.kind {
                            NodeKind::Text => {
                                let text = item.node.text.as_deref().unwrap_or("");
                                let max_w = known.width.or(match avail.width {
                                    AvailableSpace::Definite(w) => Some(w),
                                    _ => None,
                                });
                                let (w, h) = measurer.measure_text(text, &item.style, max_w);
                                Size {
                                    width: w,
                                    height: h,
                                }
                            }
                            NodeKind::Canvas
                            | NodeKind::Canvas3d
                            | NodeKind::Image
                            | NodeKind::Svg => Size {
                                width: item.node.width.unwrap_or(0.0),
                                height: item.node.height.unwrap_or(0.0),
                            },
                            NodeKind::Slider => Size {
                                width: item.node.width.unwrap_or(120.0),
                                height: item.node.height.unwrap_or(24.0),
                            },
                            NodeKind::TextInput => Size {
                                width: item.node.width.unwrap_or(180.0),
                                height: item.node.height.unwrap_or(32.0),
                            },
                            NodeKind::Box => Size::ZERO,
                        };
                        Size {
                            width: known.width.unwrap_or(intrinsic.width),
                            height: known.height.unwrap_or(intrinsic.height),
                        }
                    },
                )
            },
        )
        .map_err(|e| RenderError::Layout(format!("{e:?}")))?;

    let mut resolved: Vec<ResolvedNode> = Vec::with_capacity(arena.len());
    for (idx, item) in arena.into_iter().enumerate() {
        let lay = taffy
            .layout(taffy_ids[idx])
            .map_err(|e| RenderError::Layout(format!("{e:?}")))?;
        resolved.push(ResolvedNode {
            index: idx,
            node: item.node,
            style: item.style,
            x: lay.location.x,
            y: lay.location.y,
            width: lay.size.width,
            height: lay.size.height,
            children: item.children,
        });
    }

    // Convert relative `location` into absolute viewport coordinates.
    accumulate_abs_positions(root_idx, 0.0, 0.0, &mut resolved);

    let root_w = resolved[root_idx].width.max(viewport_width);
    let root_h = resolved[root_idx].height.max(viewport_height);

    let mut report = LayoutTreeReport {
        width: root_w,
        height: root_h,
        nodes: Vec::with_capacity(resolved.len()),
        clipped_nodes: Vec::new(),
        zero_sized_nodes: Vec::new(),
        warnings: Vec::new(),
    };

    for n in &resolved {
        let hidden = n.style.display.as_deref() == Some("none");
        let zero_sized = !hidden && (n.width <= 0.0 || n.height <= 0.0);
        let clipped = !hidden
            && (n.x < -0.5
                || n.y < -0.5
                || n.x + n.width > root_w + 0.5
                || n.y + n.height > root_h + 0.5);

        let label = n
            .node
            .key
            .clone()
            .unwrap_or_else(|| format!("{:?}#{}", n.node.kind, n.index));

        if zero_sized {
            report.zero_sized_nodes.push(label.clone());
        }
        if clipped {
            report.clipped_nodes.push(label);
        }

        report.nodes.push(LayoutNodeReport {
            index: n.index,
            key: n.node.key.clone(),
            kind: n.node.kind,
            x: n.x,
            y: n.y,
            width: n.width,
            height: n.height,
            clipped,
            zero_sized,
            text_preview: n
                .node
                .text
                .as_ref()
                .map(|t| t.chars().take(48).collect()),
        });
    }

    if !report.clipped_nodes.is_empty() {
        report.warnings.push(format!(
            "{} node(s) extend outside viewport bounds",
            report.clipped_nodes.len()
        ));
    }

    Ok(ComputedLayout {
        width: root_w,
        height: root_h,
        root_idx,
        nodes: resolved,
        report,
    })
}

fn inherit_typography(parent: &StyleProps, child: &mut StyleProps) {
    if child.color.is_none() {
        child.color = parent.color.clone();
    }
    if child.font_family.is_none() {
        child.font_family = parent.font_family.clone();
    }
    if child.font_size.is_none() {
        child.font_size = parent.font_size;
    }
    if child.font_weight.is_none() {
        child.font_weight = parent.font_weight.clone();
    }
    if child.letter_spacing.is_none() {
        child.letter_spacing = parent.letter_spacing;
    }
    if child.line_height.is_none() {
        child.line_height = parent.line_height;
    }
    if child.text_align.is_none() {
        child.text_align = parent.text_align.clone();
    }
    if child.max_lines.is_none() {
        child.max_lines = parent.max_lines;
    }
    if child.font_variant.is_none() {
        child.font_variant = parent.font_variant.clone();
    }
    if child.text_shadow.is_none() {
        child.text_shadow = parent.text_shadow.clone();
    }
}

fn collect_arena(
    node: &WidgetNode,
    parent_style: Option<&StyleProps>,
    arena: &mut Vec<ArenaNode>,
    interaction: &InteractionState,
) -> usize {
    let idx = arena.len();
    let hovered = interaction
        .hovered_key
        .as_deref()
        .is_some_and(|k| node.key.as_deref() == Some(k));
    let active = interaction
        .active_key
        .as_deref()
        .is_some_and(|k| node.key.as_deref() == Some(k));
    let mut style = resolve_node_style(node, hovered, active);
    if let Some(ps) = parent_style {
        inherit_typography(ps, &mut style);
    }
    let inherited = style.clone();
    arena.push(ArenaNode {
        node: node.clone(),
        style,
        children: Vec::new(),
    });
    let mut child_indices = Vec::with_capacity(node.children.len());
    for ch in &node.children {
        child_indices.push(collect_arena(ch, Some(&inherited), arena, interaction));
    }
    arena[idx].children = child_indices;
    idx
}

fn accumulate_abs_positions(
    idx: usize,
    parent_x: f32,
    parent_y: f32,
    nodes: &mut [ResolvedNode],
) {
    nodes[idx].x += parent_x;
    nodes[idx].y += parent_y;
    let abs_x = nodes[idx].x;
    let abs_y = nodes[idx].y;
    let children = nodes[idx].children.clone();
    for c in children {
        accumulate_abs_positions(c, abs_x, abs_y, nodes);
    }
}

fn to_taffy_style(node: &WidgetNode, s: &StyleProps) -> Style {
    let mut out = Style {
        display: match s.display.as_deref() {
            Some("grid") => Display::Grid,
            Some("none") => Display::None,
            _ => Display::Flex,
        },
        flex_direction: match s.flex_direction.as_deref() {
            Some("column") => FlexDirection::Column,
            Some("row-reverse") => FlexDirection::RowReverse,
            Some("column-reverse") => FlexDirection::ColumnReverse,
            _ => FlexDirection::Row,
        },
        flex_wrap: match s.flex_wrap.as_deref() {
            Some("wrap") => FlexWrap::Wrap,
            Some("wrap-reverse") => FlexWrap::WrapReverse,
            _ => FlexWrap::NoWrap,
        },
        align_items: match s.align_items.as_deref() {
            Some("flex-start") | Some("start") => AlignItems::FLEX_START,
            Some("center") => AlignItems::CENTER,
            Some("flex-end") | Some("end") => AlignItems::FLEX_END,
            Some("stretch") => AlignItems::STRETCH,
            Some("baseline") => AlignItems::BASELINE,
            _ => AlignItems::NORMAL,
        },
        align_self: match s.align_self.as_deref() {
            Some("flex-start") | Some("start") => Some(AlignSelf::FLEX_START),
            Some("center") => Some(AlignSelf::CENTER),
            Some("flex-end") | Some("end") => Some(AlignSelf::FLEX_END),
            Some("stretch") => Some(AlignSelf::STRETCH),
            _ => None,
        },
        justify_content: match s.justify_content.as_deref() {
            Some("flex-start") | Some("start") => JustifyContent::FLEX_START,
            Some("center") => JustifyContent::CENTER,
            Some("flex-end") | Some("end") => JustifyContent::FLEX_END,
            Some("space-between") => JustifyContent::SPACE_BETWEEN,
            Some("space-around") => JustifyContent::SPACE_AROUND,
            Some("space-evenly") => JustifyContent::SPACE_EVENLY,
            _ => JustifyContent::NORMAL,
        },
        position: match s.position.as_deref() {
            Some("absolute") => Position::Absolute,
            _ => Position::Relative,
        },
        overflow: match s.overflow.as_deref() {
            Some("hidden") => Point {
                x: Overflow::Hidden,
                y: Overflow::Hidden,
            },
            _ => Point {
                x: Overflow::Visible,
                y: Overflow::Visible,
            },
        },
        ..Default::default()
    };

    if let Some(gap) = &s.gap {
        let lp = to_lp(gap);
        out.gap = Size {
            width: lp,
            height: lp,
        };
    }
    if let Some(cg) = &s.column_gap {
        out.gap.width = to_lp(cg);
    }
    if let Some(rg) = &s.row_gap {
        out.gap.height = to_lp(rg);
    }

    if let Some(pad) = &s.padding {
        out.padding = to_rect_lp(pad);
    }
    if let Some(v) = &s.padding_top {
        out.padding.top = to_lp(v);
    }
    if let Some(v) = &s.padding_right {
        out.padding.right = to_lp(v);
    }
    if let Some(v) = &s.padding_bottom {
        out.padding.bottom = to_lp(v);
    }
    if let Some(v) = &s.padding_left {
        out.padding.left = to_lp(v);
    }

    if let Some(mar) = &s.margin {
        out.margin = to_rect_lpa(mar);
    }
    if let Some(v) = &s.margin_top {
        out.margin.top = to_lpa(v);
    }
    if let Some(v) = &s.margin_right {
        out.margin.right = to_lpa(v);
    }
    if let Some(v) = &s.margin_bottom {
        out.margin.bottom = to_lpa(v);
    }
    if let Some(v) = &s.margin_left {
        out.margin.left = to_lpa(v);
    }

    if let Some(w) = &s.width {
        out.size.width = to_dim(w);
    } else if matches!(
        node.kind,
        NodeKind::Canvas | NodeKind::Canvas3d | NodeKind::Image | NodeKind::Svg
    ) && let Some(w) = node.width
    {
        out.size.width = Dimension::length(w);
    }

    if let Some(h) = &s.height {
        out.size.height = to_dim(h);
    } else if matches!(
        node.kind,
        NodeKind::Canvas | NodeKind::Canvas3d | NodeKind::Image | NodeKind::Svg
    ) && let Some(h) = node.height
    {
        out.size.height = Dimension::length(h);
    }

    if let Some(w) = &s.min_width {
        out.min_size.width = to_lpa(w);
    }
    if let Some(h) = &s.min_height {
        out.min_size.height = to_lpa(h);
    }
    if let Some(w) = &s.max_width {
        out.max_size.width = to_lpa(w);
    }
    if let Some(h) = &s.max_height {
        out.max_size.height = to_lpa(h);
    }

    if let Some(fg) = s.flex_grow {
        out.flex_grow = fg;
    }
    if let Some(fs) = s.flex_shrink {
        out.flex_shrink = fs;
    }
    if let Some(fb) = &s.flex_basis {
        out.flex_basis = to_dim(fb);
    }

    if let Some(t) = &s.top {
        out.inset.top = to_lpa(t);
    }
    if let Some(r) = &s.right {
        out.inset.right = to_lpa(r);
    }
    if let Some(b) = &s.bottom {
        out.inset.bottom = to_lpa(b);
    }
    if let Some(l) = &s.left {
        out.inset.left = to_lpa(l);
    }

    if let Some(bw) = s.border_width
        && bw > 0.0
    {
        out.border = Rect::length(bw);
    }

    if let Some(cols) = &s.grid_template_columns {
        if let Some(n) = parse_repeat_cols(cols) {
            out.grid_template_columns = vec![repeat(n, vec![fr(1.0)])];
        }
    }

    out
}

fn parse_repeat_cols(raw: &str) -> Option<u16> {
    let trimmed = raw.trim();
    if let Some(inner) = trimmed
        .strip_prefix("repeat(")
        .and_then(|s| s.split(',').next())
    {
        return inner.trim().parse::<u16>().ok();
    }
    None
}

fn to_dim(v: &ScalarOrPx) -> Dimension {
    match v {
        ScalarOrPx::Px(px) => Dimension::length(*px),
        ScalarOrPx::Text(t) => {
            let s = t.trim();
            if s.eq_ignore_ascii_case("auto") {
                Dimension::auto()
            } else if let Some(p) = s.strip_suffix('%').and_then(|n| n.parse::<f32>().ok()) {
                Dimension::percent(p / 100.0)
            } else if let Ok(px) = s.strip_suffix("px").unwrap_or(s).parse::<f32>() {
                Dimension::length(px)
            } else {
                Dimension::auto()
            }
        }
    }
}

fn to_lp(v: &ScalarOrPx) -> LengthPercentage {
    match v {
        ScalarOrPx::Px(px) => LengthPercentage::length(*px),
        ScalarOrPx::Text(t) => {
            let s = t.trim();
            if let Some(p) = s.strip_suffix('%').and_then(|n| n.parse::<f32>().ok()) {
                LengthPercentage::percent(p / 100.0)
            } else if let Ok(px) = s.strip_suffix("px").unwrap_or(s).parse::<f32>() {
                LengthPercentage::length(px)
            } else {
                LengthPercentage::length(0.0)
            }
        }
    }
}

fn to_lpa(v: &ScalarOrPx) -> LengthPercentageAuto {
    match v {
        ScalarOrPx::Px(px) => LengthPercentageAuto::length(*px),
        ScalarOrPx::Text(t) => {
            let s = t.trim();
            if s.eq_ignore_ascii_case("auto") {
                LengthPercentageAuto::auto()
            } else if let Some(p) = s.strip_suffix('%').and_then(|n| n.parse::<f32>().ok()) {
                LengthPercentageAuto::percent(p / 100.0)
            } else if let Ok(px) = s.strip_suffix("px").unwrap_or(s).parse::<f32>() {
                LengthPercentageAuto::length(px)
            } else {
                LengthPercentageAuto::length(0.0)
            }
        }
    }
}

fn parse_css_quad(s: &str) -> [f32; 4] {
    let mut vals: Vec<f32> = Vec::new();
    for tok in s.split_whitespace() {
        let raw = tok.strip_suffix("px").unwrap_or(tok).trim();
        match raw.parse::<f32>() {
            Ok(v) if v.is_finite() => vals.push(v),
            // A non-finite or unparseable value rejects the whole quad instead
            // of silently changing the CSS arity.
            _ => return [0.0; 4],
        }
    }
    match vals.as_slice() {
        [a] => [*a, *a, *a, *a],
        [v, h] => [*v, *h, *v, *h],
        [t, h, b] => [*t, *h, *b, *h],
        [t, r, b, l] => [*t, *r, *b, *l],
        _ => [0.0; 4],
    }
}

fn to_rect_lp(sp: &SpacingSpec) -> Rect<LengthPercentage> {
    match sp {
        SpacingSpec::Uniform(v) => Rect::length(*v),
        SpacingSpec::Pair([v, h]) => Rect {
            top: LengthPercentage::length(*v),
            bottom: LengthPercentage::length(*v),
            left: LengthPercentage::length(*h),
            right: LengthPercentage::length(*h),
        },
        SpacingSpec::Quad([t, r, b, l]) => Rect {
            top: LengthPercentage::length(*t),
            right: LengthPercentage::length(*r),
            bottom: LengthPercentage::length(*b),
            left: LengthPercentage::length(*l),
        },
        SpacingSpec::Text(s) => {
            let [t, r, b, l] = parse_css_quad(s);
            Rect {
                top: LengthPercentage::length(t),
                right: LengthPercentage::length(r),
                bottom: LengthPercentage::length(b),
                left: LengthPercentage::length(l),
            }
        }
    }
}

fn to_rect_lpa(sp: &SpacingSpec) -> Rect<LengthPercentageAuto> {
    match sp {
        SpacingSpec::Uniform(v) => Rect::length(*v),
        SpacingSpec::Pair([v, h]) => Rect {
            top: LengthPercentageAuto::length(*v),
            bottom: LengthPercentageAuto::length(*v),
            left: LengthPercentageAuto::length(*h),
            right: LengthPercentageAuto::length(*h),
        },
        SpacingSpec::Quad([t, r, b, l]) => Rect {
            top: LengthPercentageAuto::length(*t),
            right: LengthPercentageAuto::length(*r),
            bottom: LengthPercentageAuto::length(*b),
            left: LengthPercentageAuto::length(*l),
        },
        SpacingSpec::Text(s) => {
            let [t, r, b, l] = parse_css_quad(s);
            Rect {
                top: LengthPercentageAuto::length(t),
                right: LengthPercentageAuto::length(r),
                bottom: LengthPercentageAuto::length(b),
                left: LengthPercentageAuto::length(l),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct StubMeasurer;
    impl TextMeasurer for StubMeasurer {
        fn measure_text(&self, text: &str, style: &StyleProps, _max_width: Option<f32>) -> (f32, f32) {
            let fs = style.font_size.unwrap_or(14.0);
            (text.len() as f32 * fs * 0.55, fs * 1.25)
        }
    }

    #[test]
    fn computes_flexbox_layout_and_detects_clipping() {
        let root = WidgetNode {
            key: Some("root".into()),
            kind: NodeKind::Box,
            class_name: Some("flex flex-col p-4 gap-2".into()),
            style: StyleProps {
                width: Some(ScalarOrPx::Px(200.0)),
                height: Some(ScalarOrPx::Px(100.0)),
                ..Default::default()
            },
            children: vec![WidgetNode {
                key: Some("title".into()),
                kind: NodeKind::Text,
                text: Some("Hello".into()),
                ..Default::default()
            }],
            ..Default::default()
        };

        let computed = compute_layout(&root, 200.0, 100.0, &StubMeasurer).expect("layout");
        assert!(computed.report.clipped_nodes.is_empty());
        assert_eq!(computed.nodes.len(), 2);
        assert_eq!(computed.nodes[1].x, 16.0);
        assert_eq!(computed.nodes[1].y, 16.0);
    }

    #[test]
    fn inherits_div_typography_and_parses_css_string_padding() {        let root = WidgetNode {
            key: Some("pill".into()),
            kind: NodeKind::Box,
            style: StyleProps {
                padding: Some(SpacingSpec::Text("6px 12px".into())),
                font_size: Some(42.0),
                color: Some("#7cf3ff".into()),
                text_shadow: Some("0 2px 4px rgba(0,0,0,0.8)".into()),
                ..Default::default()
            },
            children: vec![WidgetNode {
                key: Some("clock".into()),
                kind: NodeKind::Text,
                text: Some("12:34".into()),
                ..Default::default()
            }],
            ..Default::default()
        };
        let computed = compute_layout(&root, 300.0, 120.0, &StubMeasurer).expect("layout");
        assert_eq!(computed.nodes[1].x, 12.0);
        assert_eq!(computed.nodes[1].y, 6.0);
        assert_eq!(computed.nodes[1].style.font_size, Some(42.0));
        assert_eq!(computed.nodes[1].style.color.as_deref(), Some("#7cf3ff"));
        assert_eq!(
            computed.nodes[1].style.text_shadow.as_deref(),
            Some("0 2px 4px rgba(0,0,0,0.8)")
        );
    }

    #[test]
    fn parses_css_quad_arities_idempotently_and_rejects_non_finite() {
        assert_eq!(parse_css_quad("3px"), [3.0, 3.0, 3.0, 3.0]);
        assert_eq!(parse_css_quad("1px 2px"), [1.0, 2.0, 1.0, 2.0]);
        assert_eq!(parse_css_quad("1px 2px 3px"), [1.0, 2.0, 3.0, 2.0]);
        assert_eq!(parse_css_quad("1px 2px 3px 4px"), [1.0, 2.0, 3.0, 4.0]);
        // Idempotent on an already-expanded 4-tuple.
        assert_eq!(parse_css_quad("1 2 3 4"), parse_css_quad("1 2 3 4"));

        for bad in [
            "",
            "NaN",
            "inf",
            "-inf",
            "1px NaN",
            "1px 2px inf",
            "1 px",
            "1px junk",
            "1px 2px 3px 4px 5px",
        ] {
            assert_eq!(parse_css_quad(bad), [0.0; 4], "{bad}");
        }
    }
}
