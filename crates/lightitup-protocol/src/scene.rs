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
    Canvas3d,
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
    pub scene3d: Option<Scene3dSpec>,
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

/// Severity of an agent-facing diagnostic.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    #[default]
    Warning,
}

/// Factual, actionable problem report surfaced to authoring agents (preview, MCP, showcase).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Diagnostic {
    pub severity: Severity,
    pub code: String,
    pub message: String,
    pub hint: Option<String>,
    pub source: Option<String>,
}

impl Diagnostic {
    pub fn error(code: &str, message: impl Into<String>) -> Self {
        Self { severity: Severity::Error, code: code.into(), message: message.into(), ..Default::default() }
    }
    pub fn warning(code: &str, message: impl Into<String>) -> Self {
        Self { severity: Severity::Warning, code: code.into(), message: message.into(), ..Default::default() }
    }
    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }
    pub fn with_source(mut self, source: impl Into<String>) -> Self {
        self.source = Some(source.into());
        self
    }
}

/// Per-frame 3D render statistics reported by previews.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Render3dStats {
    pub triangles: u64,
    pub draw_calls: u32,
    pub render3d_ms: f64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum ToneMapping {
    None,
    #[default]
    Neutral,
    Aces,
    Agx,
    Reinhard,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Environment3dSpec {
    pub map: Option<String>,
    pub wgsl: Option<String>,
    pub intensity: f32,
    pub background: bool,
    pub rotation_deg: f32,
}

impl Default for Environment3dSpec {
    fn default() -> Self {
        Self { map: None, wgsl: None, intensity: 1.0, background: false, rotation_deg: 0.0 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Bloom3dSpec {
    pub threshold: f32,
    pub strength: f32,
    pub radius: f32,
}

impl Default for Bloom3dSpec {
    fn default() -> Self {
        Self { threshold: 1.0, strength: 0.5, radius: 0.5 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Fog3dSpec {
    pub color: String,
    pub density: Option<f32>,
    pub near: Option<f32>,
    pub far: Option<f32>,
}

impl Default for Fog3dSpec {
    fn default() -> Self {
        Self { color: "#ffffff".into(), density: None, near: None, far: None }
    }
}

/// Hardware-accelerated 3D (`wgpu` DX12 + WGSL) scene description for `<canvas3d>`, `<scene3d>`, and `<shader>`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Scene3dSpec {
    pub clear_color: Option<String>,
    pub ambient_color: Option<String>,
    pub ambient_intensity: f32,
    pub camera: Camera3dSpec,
    pub lights: Vec<Light3dSpec>,
    pub meshes: Vec<Mesh3dSpec>,
    pub shader: Option<Shader3dSpec>,
    pub environment: Option<Environment3dSpec>,
    pub tone_mapping: ToneMapping,
    pub exposure: f32,
    pub bloom: Option<Bloom3dSpec>,
    pub fog: Option<Fog3dSpec>,
    /// Diagnostics recorded by the JS recorder; drained into preview reports.
    pub diagnostics: Vec<Diagnostic>,
    pub width: Option<f32>,
    pub height: Option<f32>,
    /// Enable 60fps 3D animation loop (`true` when `draw(ctx, frame)`, `animate`, `fps`, or active glTF clip is set).
    pub animate: bool,
    /// Target frame rate cap for animated 3D scenes (default `60` when omitted).
    pub fps: Option<u32>,
    /// Evaluation time in seconds (set on uniform/tick animation or `widget preview --frames`).
    pub time: Option<f32>,
    /// True when `draw(ctx, frame)` requested per-frame JS callback re-evaluation instead of uniform-only ticking.
    pub js_animated: bool,
    /// Enable built-in mouse drag orbit & wheel zoom around `camera.target`.
    pub orbit: bool,
    /// True when per-mesh `onClick`/`onHover` or `onMeshClick`/`onMeshHover` handlers are registered.
    pub pickable: bool,
}

impl Default for Scene3dSpec {
    fn default() -> Self {
        Self {
            clear_color: None,
            ambient_color: None,
            ambient_intensity: 0.0,
            camera: Camera3dSpec::default(),
            lights: Vec::new(),
            meshes: Vec::new(),
            shader: None,
            environment: None,
            tone_mapping: ToneMapping::Neutral,
            exposure: 1.0,
            bloom: None,
            fog: None,
            diagnostics: Vec::new(),
            width: None,
            height: None,
            animate: false,
            fps: None,
            time: None,
            js_animated: false,
            orbit: false,
            pickable: false,
        }
    }
}

/// Raycast hit details delivered to `onMeshClick` / `onMeshHover` and per-mesh 3D handlers.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PickHit3d {
    pub key: Option<String>,
    pub mesh_index: usize,
    pub instance_index: Option<usize>,
    pub distance: f32,
    pub point: [f32; 3],
    pub normal: [f32; 3],
}

/// Per-frame timing argument passed to `<canvas3d draw={(ctx, frame) => ...} />`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Frame3dInfo {
    pub time: f32,
    pub dt: f32,
    pub index: u64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum CameraKind {
    #[default]
    Perspective,
    Orthographic,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct CameraFit {
    /// Mesh keys to frame; empty frames every mesh.
    pub targets: Vec<String>,
    pub padding: f32,
}

impl Default for CameraFit {
    fn default() -> Self {
        Self { targets: Vec::new(), padding: 0.1 }
    }
}

/// Camera configuration for a `Scene3dSpec` (three.js `PerspectiveCamera` defaults).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Camera3dSpec {
    pub position: [f32; 3],
    pub target: [f32; 3],
    pub up: [f32; 3],
    #[serde(alias = "fov")]
    pub fov_deg: f32,
    pub near: f32,
    pub far: f32,
    #[serde(rename = "type")]
    pub kind: CameraKind,
    /// Visible world height for orthographic cameras.
    pub ortho_height: f32,
    pub fit: Option<CameraFit>,
}

impl Default for Camera3dSpec {
    fn default() -> Self {
        Self {
            position: [0.0, 0.0, 5.0],
            target: [0.0, 0.0, 0.0],
            up: [0.0, 1.0, 0.0],
            fov_deg: 50.0,
            near: 0.05,
            far: 100.0,
            kind: CameraKind::Perspective,
            ortho_height: 2.0,
            fit: None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum LightKind {
    #[default]
    Directional,
    Point,
    Spot,
    Hemisphere,
    Ambient,
}

/// Light source for a `Scene3dSpec` (three.js physical units).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Light3dSpec {
    pub position: [f32; 3],
    pub color: String,
    pub intensity: f32,
    pub kind: LightKind,
    pub target: [f32; 3],
    /// Point/spot cutoff distance; 0 = infinite.
    pub distance: f32,
    pub decay: f32,
    pub angle_deg: f32,
    pub penumbra: f32,
    pub ground_color: Option<String>,
    pub cast_shadow: bool,
    pub shadow_bias: f32,
    pub shadow_normal_bias: f32,
    pub shadow_radius: f32,
    pub shadow_map_size: u32,
}

impl Default for Light3dSpec {
    fn default() -> Self {
        Self {
            position: [3.0, 5.0, 4.0],
            color: "#ffffff".into(),
            intensity: 1.0,
            kind: LightKind::Directional,
            target: [0.0, 0.0, 0.0],
            distance: 0.0,
            decay: 2.0,
            angle_deg: 60.0,
            penumbra: 0.0,
            ground_color: None,
            cast_shadow: false,
            shadow_bias: -0.0005,
            shadow_normal_bias: 0.02,
            shadow_radius: 1.0,
            shadow_map_size: 2048,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Default)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    #[default]
    Front,
    Back,
    Double,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Geometry3dSpec {
    pub positions: Vec<f32>,
    pub normals: Vec<f32>,
    pub uvs: Vec<f32>,
    pub indices: Vec<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Transform3dSpec {
    pub position: [f32; 3],
    pub rotation_deg: [f32; 3],
    pub scale: [f32; 3],
}

impl Default for Transform3dSpec {
    fn default() -> Self {
        Self { position: [0.0; 3], rotation_deg: [0.0; 3], scale: [1.0; 3] }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Instance3dSpec {
    pub position: [f32; 3],
    pub rotation_deg: [f32; 3],
    pub scale: [f32; 3],
    pub color: Option<String>,
}

impl Default for Instance3dSpec {
    fn default() -> Self {
        Self { position: [0.0; 3], rotation_deg: [0.0; 3], scale: [1.0; 3], color: None }
    }
}

/// Mesh instance inside a `Scene3dSpec` (three.js `MeshStandardMaterial` semantics).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Mesh3dSpec {
    pub key: Option<String>,
    pub primitive: String,
    pub position: [f32; 3],
    pub rotation_deg: [f32; 3],
    pub scale: [f32; 3],
    pub color: String,
    pub emissive: Option<String>,
    pub emissive_intensity: f32,
    #[serde(alias = "metallic")]
    pub metalness: f32,
    pub roughness: f32,
    pub opacity: f32,
    pub transparent: bool,
    pub side: Side,
    pub wireframe: bool,
    pub segments: Option<u32>,
    pub map: Option<String>,
    pub normal_map: Option<String>,
    pub roughness_map: Option<String>,
    pub metalness_map: Option<String>,
    pub emissive_map: Option<String>,
    pub ao_map: Option<String>,
    pub normal_scale: f32,
    /// Agent WGSL surface hook (`fn surface(s: SurfaceIn) -> Surface`).
    pub wgsl: Option<String>,
    pub uniforms: Vec<f32>,
    pub radius: Option<f32>,
    pub height: Option<f32>,
    pub width: Option<f32>,
    pub depth: Option<f32>,
    pub tube: Option<f32>,
    pub inner_radius: Option<f32>,
    pub geometry: Option<Geometry3dSpec>,
    pub model: Option<String>,
    pub instances: Vec<Instance3dSpec>,
    /// Group transforms, outermost first.
    pub parents: Vec<Transform3dSpec>,
    pub cast_shadow: bool,
    pub receive_shadow: bool,
    /// Optional glTF animation clip selector (`"*"` / clip name / `"0"` index).
    pub animation: Option<String>,
    /// Explicit glTF animation time override in seconds (`None` follows scene time).
    pub animation_time: Option<f32>,
    /// Playback speed multiplier for glTF animations (default `1.0`).
    #[serde(default = "default_animation_speed")]
    pub animation_speed: f32,
    /// Loop glTF animations when time exceeds clip duration (default `true`).
    #[serde(default = "default_animation_loop")]
    pub animation_loop: bool,
    /// Optional morph target weight overrides (`0..=1`).
    pub morph_weights: Vec<f32>,
}

fn default_animation_speed() -> f32 {
    1.0
}

fn default_animation_loop() -> bool {
    true
}

impl Default for Mesh3dSpec {
    fn default() -> Self {
        Self {
            key: None,
            primitive: "box".into(),
            position: [0.0; 3],
            rotation_deg: [0.0; 3],
            scale: [1.0; 3],
            color: "#ffffff".into(),
            emissive: None,
            emissive_intensity: 1.0,
            metalness: 0.0,
            roughness: 1.0,
            opacity: 1.0,
            transparent: false,
            side: Side::Front,
            wireframe: false,
            segments: None,
            map: None,
            normal_map: None,
            roughness_map: None,
            metalness_map: None,
            emissive_map: None,
            ao_map: None,
            normal_scale: 1.0,
            wgsl: None,
            uniforms: Vec::new(),
            radius: None,
            height: None,
            width: None,
            depth: None,
            tube: None,
            inner_radius: None,
            geometry: None,
            model: None,
            instances: Vec::new(),
            parents: Vec::new(),
            cast_shadow: false,
            receive_shadow: false,
            animation: None,
            animation_time: None,
            animation_speed: 1.0,
            animation_loop: true,
            morph_weights: Vec::new(),
        }
    }
}

/// Custom WGSL shader pass rendered natively on `wgpu` DX12.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Shader3dSpec {
    pub wgsl: String,
    pub time: f32,
    pub uniforms: Vec<f32>,
    pub audio_bands: Vec<f32>,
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

    #[test]
    fn roundtrips_canvas3d_scene_spec_json() {
        let node = WidgetNode {
            key: Some("orbit".into()),
            kind: NodeKind::Canvas3d,
            width: Some(240.0),
            height: Some(240.0),
            scene3d: Some(Scene3dSpec {
                clear_color: Some("rgba(0,0,0,0)".into()),
                ambient_color: Some("#89b4fa".into()),
                ambient_intensity: 0.4,
                camera: Camera3dSpec {
                    position: [0.0, 2.0, 5.0],
                    ..Default::default()
                },
                lights: vec![Light3dSpec {
                    position: [4.0, 6.0, 3.0],
                    color: "#ff5a36".into(),
                    intensity: 1.4,
                    kind: LightKind::Point,
                    ..Default::default()
                }],
                meshes: vec![Mesh3dSpec {
                    primitive: "torus".into(),
                    rotation_deg: [25.0, 45.0, 0.0],
                    metalness: 0.85,
                    roughness: 0.2,
                    ..Default::default()
                }],
                shader: Some(Shader3dSpec {
                    wgsl: "return vec4<f32>(in.uv, 0.5, 1.0);".into(),
                    time: 1.5,
                    uniforms: vec![0.42],
                    audio_bands: vec![0.1, 0.2],
                }),
                ..Default::default()
            }),
            ..Default::default()
        };

        let raw = serde_json::to_string(&node).expect("serialize 3d");
        let back: WidgetNode = serde_json::from_str(&raw).expect("deserialize 3d");
        assert_eq!(node, back);
    }

    #[test]
    fn parses_v010_scene_json_with_aliases() {
        let raw = r#"{"camera":{"position":[0,0,5],"fov":30},"lights":[{"position":[1,2,3],"kind":"point"}],
                      "meshes":[{"primitive":"sphere","metallic":0.7}]}"#;
        let s: Scene3dSpec = serde_json::from_str(raw).unwrap();
        assert_eq!(s.camera.fov_deg, 30.0);
        assert_eq!(s.lights[0].kind, LightKind::Point);
        assert_eq!(s.meshes[0].metalness, 0.7);
        assert_eq!(s.ambient_intensity, 0.0);
        assert_eq!(s.tone_mapping, ToneMapping::Neutral);
    }

    #[test]
    fn mesh_defaults_match_three_standard_material() {
        let m = Mesh3dSpec::default();
        assert_eq!((m.color.as_str(), m.roughness, m.metalness), ("#ffffff", 1.0, 0.0));
        assert!(!m.cast_shadow && !m.receive_shadow);
    }

    #[test]
    fn diagnostic_severity_serializes_lowercase() {
        let d = Diagnostic {
            severity: Severity::Error,
            code: "x".into(),
            message: "m".into(),
            hint: None,
            source: None,
        };
        assert!(serde_json::to_string(&d).unwrap().contains(r#""severity":"error""#));
    }

    #[test]
    fn parses_new_scene_fields_camelcase() {
        let raw = r#"{"toneMapping":"agx","exposure":1.5,"camera":{"type":"orthographic","orthoHeight":3,"fit":{"targets":["a"]}},
                      "environment":{"wgsl":"fn sky(d: vec3f) -> vec3f { return d; }","background":true},
                      "lights":[{"kind":"spot","angleDeg":30,"castShadow":true}],
                      "meshes":[{"key":"a","primitive":"model","model":"asset://m.glb","normalMap":"asset://n.png",
                                 "instances":[{"position":[1,0,0]}],"parents":[{"position":[0,1,0]}],"side":"double"}]}"#;
        let s: Scene3dSpec = serde_json::from_str(raw).unwrap();
        assert_eq!(s.tone_mapping, ToneMapping::Agx);
        assert_eq!(s.camera.kind, CameraKind::Orthographic);
        assert_eq!(s.camera.fit.as_ref().unwrap().padding, 0.1);
        assert!(s.environment.as_ref().unwrap().background);
        assert_eq!(s.lights[0].kind, LightKind::Spot);
        assert_eq!(s.lights[0].shadow_map_size, 2048);
        let m = &s.meshes[0];
        assert_eq!(m.side, Side::Double);
        assert_eq!(m.instances[0].scale, [1.0, 1.0, 1.0]);
        assert_eq!(m.parents[0].scale, [1.0, 1.0, 1.0]);
        assert_eq!(m.normal_map.as_deref(), Some("asset://n.png"));
    }
}
