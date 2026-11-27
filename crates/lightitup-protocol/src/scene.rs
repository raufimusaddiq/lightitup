use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "PascalCase")]
pub enum NodeKind {
    #[default]
    Box,
    Text,
    Svg,
    Image,
    Canvas,
    Slider,
    TextInput,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct WidgetNode {
    pub key: Option<String>,
    pub kind: NodeKind,
    #[serde(alias = "class", alias = "class_name")]
    pub class_name: Option<String>,
    pub style: StyleProps,
    pub motion: Option<MotionSpec>,
    pub handlers: EventBindings,
    pub live: Option<LiveBinding>,
    pub text: Option<String>,
    pub svg: Option<String>,
    pub image: Option<String>,
    pub width: Option<f32>,
    pub height: Option<f32>,
    pub value: Option<f64>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub placeholder: Option<String>,
    pub canvas_ops: Vec<CanvasOp>,
    pub children: Vec<WidgetNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct StyleProps {
    pub display: Option<String>,
    #[serde(alias = "flex_direction")]
    pub flex_direction: Option<String>,
    #[serde(alias = "flex_wrap")]
    pub flex_wrap: Option<String>,
    #[serde(alias = "align_items")]
    pub align_items: Option<String>,
    #[serde(alias = "align_self")]
    pub align_self: Option<String>,
    #[serde(alias = "justify_content")]
    pub justify_content: Option<String>,
    pub gap: Option<ScalarOrPx>,
    #[serde(alias = "row_gap")]
    pub row_gap: Option<ScalarOrPx>,
    #[serde(alias = "column_gap")]
    pub column_gap: Option<ScalarOrPx>,

    pub padding: Option<SpacingSpec>,
    #[serde(alias = "padding_top")]
    pub padding_top: Option<ScalarOrPx>,
    #[serde(alias = "padding_right")]
    pub padding_right: Option<ScalarOrPx>,
    #[serde(alias = "padding_bottom")]
    pub padding_bottom: Option<ScalarOrPx>,
    #[serde(alias = "padding_left")]
    pub padding_left: Option<ScalarOrPx>,

    pub margin: Option<SpacingSpec>,
    #[serde(alias = "margin_top")]
    pub margin_top: Option<ScalarOrPx>,
    #[serde(alias = "margin_right")]
    pub margin_right: Option<ScalarOrPx>,
    #[serde(alias = "margin_bottom")]
    pub margin_bottom: Option<ScalarOrPx>,
    #[serde(alias = "margin_left")]
    pub margin_left: Option<ScalarOrPx>,

    pub width: Option<ScalarOrPx>,
    pub height: Option<ScalarOrPx>,
    #[serde(alias = "min_width")]
    pub min_width: Option<ScalarOrPx>,
    #[serde(alias = "max_width")]
    pub max_width: Option<ScalarOrPx>,
    #[serde(alias = "min_height")]
    pub min_height: Option<ScalarOrPx>,
    #[serde(alias = "max_height")]
    pub max_height: Option<ScalarOrPx>,

    #[serde(alias = "flex_grow", alias = "flex")]
    pub flex_grow: Option<f32>,
    #[serde(alias = "flex_shrink")]
    pub flex_shrink: Option<f32>,
    #[serde(alias = "flex_basis")]
    pub flex_basis: Option<ScalarOrPx>,
    #[serde(alias = "grid_template_columns")]
    pub grid_template_columns: Option<String>,

    pub position: Option<String>,
    pub top: Option<ScalarOrPx>,
    pub right: Option<ScalarOrPx>,
    pub bottom: Option<ScalarOrPx>,
    pub left: Option<ScalarOrPx>,

    #[serde(alias = "backgroundColor", alias = "background_color", alias = "fill")]
    pub background: Option<String>,
    pub color: Option<String>,

    #[serde(alias = "font_family")]
    pub font_family: Option<String>,
    #[serde(alias = "font_size")]
    pub font_size: Option<f32>,
    #[serde(alias = "font_weight")]
    pub font_weight: Option<FontWeightSpec>,
    #[serde(alias = "letter_spacing")]
    pub letter_spacing: Option<f32>,
    #[serde(alias = "line_height")]
    pub line_height: Option<f32>,
    #[serde(alias = "text_align")]
    pub text_align: Option<String>,
    #[serde(alias = "max_lines")]
    pub max_lines: Option<u32>,
    #[serde(alias = "font_variant")]
    pub font_variant: Option<String>,

    #[serde(alias = "border_radius")]
    pub border_radius: Option<f32>,
    #[serde(alias = "border_width")]
    pub border_width: Option<f32>,
    #[serde(alias = "border_color")]
    pub border_color: Option<String>,

    #[serde(alias = "box_shadow")]
    pub box_shadow: Option<String>,
    #[serde(alias = "text_shadow")]
    pub text_shadow: Option<String>,
    pub opacity: Option<f32>,
    #[serde(alias = "backdrop_blur")]
    pub backdrop_blur: Option<String>,
    pub overflow: Option<String>,
    pub transform: Option<TransformSpec>,

    #[serde(alias = "_hover", alias = "hover")]
    pub hover: Option<Box<StyleProps>>,
    #[serde(alias = "_active", alias = "active")]
    pub active: Option<Box<StyleProps>>,

    pub transition: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum ScalarOrPx {
    Px(f32),
    Text(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum SpacingSpec {
    Uniform(f32),
    Text(String),
    Pair([f32; 2]),
    Quad([f32; 4]),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum FontWeightSpec {
    Numeric(u16),
    Named(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct TransformSpec {
    pub scale: Option<f32>,
    pub rotate_deg: Option<f32>,
    pub translate_x: Option<f32>,
    pub translate_y: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct MotionSpec {
    pub spring: Option<String>,
    pub duration_s: Option<f32>,
    pub bounce: Option<f32>,
    pub enter: Option<String>,
    pub exit: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct EventBindings {
    pub on_click: Option<String>,
    pub on_middle_click: Option<String>,
    pub on_double_click: Option<String>,
    pub on_hover: Option<String>,
    pub on_wheel: Option<String>,
    pub on_drag: Option<String>,
    pub on_change: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LiveBinding {
    pub source: String,
    pub property: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "op", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum CanvasOp {
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        #[serde(default)]
        fill: Option<String>,
        #[serde(default)]
        stroke: Option<String>,
        #[serde(default)]
        stroke_width: Option<f32>,
    },
    RoundRect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        #[serde(default)]
        fill: Option<String>,
        #[serde(default)]
        stroke: Option<String>,
        #[serde(default)]
        stroke_width: Option<f32>,
    },
    Line {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        stroke: String,
        #[serde(default = "default_stroke_width")]
        width: f32,
    },
    Circle {
        cx: f32,
        cy: f32,
        r: f32,
        #[serde(default)]
        fill: Option<String>,
        #[serde(default)]
        stroke: Option<String>,
        #[serde(default)]
        stroke_width: Option<f32>,
    },
    Arc {
        cx: f32,
        cy: f32,
        r: f32,
        start_rad: f32,
        end_rad: f32,
        stroke: String,
        #[serde(default = "default_stroke_width")]
        width: f32,
        #[serde(default)]
        cap: Option<String>,
    },
    Bars {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        values: Vec<f32>,
        #[serde(default)]
        gap: f32,
        #[serde(default)]
        radius: f32,
        fill: String,
    },
    Text {
        x: f32,
        y: f32,
        text: String,
        color: String,
        #[serde(default = "default_canvas_font_size")]
        size: f32,
    },
    /// Smooth Direct2D area-filled sparkline curve with optional glowing terminal indicator.
    Sparkline {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        values: Vec<f32>,
        stroke: String,
        #[serde(default)]
        fill: Option<String>,
        #[serde(default = "default_stroke_width")]
        width: f32,
        #[serde(default)]
        dot: Option<String>,
    },
    /// Native Direct2D `ID2D1RadialGradientBrush` volumetric glow orb.
    RadialGlow {
        cx: f32,
        cy: f32,
        rx: f32,
        ry: f32,
        inner: String,
        outer: String,
    },
}

fn default_stroke_width() -> f32 {
    2.0
}

fn default_canvas_font_size() -> f32 {
    12.0
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LayoutNodeReport {
    pub index: usize,
    pub key: Option<String>,
    pub kind: NodeKind,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub clipped: bool,
    pub zero_sized: bool,
    pub text_preview: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct LayoutTreeReport {
    pub width: f32,
    pub height: f32,
    pub nodes: Vec<LayoutNodeReport>,
    pub clipped_nodes: Vec<String>,
    pub zero_sized_nodes: Vec<String>,
    pub warnings: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_widget_node_json() {
        let node = WidgetNode {
            key: Some("root".into()),
            kind: NodeKind::Box,
            class_name: Some("flex flex-col p-4 rounded-2xl bg-black/60".into()),
            style: StyleProps {
                width: Some(ScalarOrPx::Px(320.0)),
                height: Some(ScalarOrPx::Px(140.0)),
                ..Default::default()
            },
            children: vec![WidgetNode {
                kind: NodeKind::Text,
                text: Some("17:30".into()),
                ..Default::default()
            }],
            ..Default::default()
        };

        let raw = serde_json::to_string(&node).expect("serialize");
        let back: WidgetNode = serde_json::from_str(&raw).expect("deserialize");
        assert_eq!(node, back);
    }
}
