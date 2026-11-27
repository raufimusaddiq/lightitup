//! Native Direct2D / DirectWrite renderer, `Windows.UI.Composition` live desktop presenter,
//! `taffy` layout solver, utility class parser, and analytic spring engine for LightItUp.

pub mod color;
pub mod composition;
pub mod d2d_headless;
pub mod layout;
pub mod spring;
pub mod style_parser;
pub mod svg_path;

pub use color::{GradientStop, PaintFill, Rgba, ShadowSpec, parse_box_shadow, parse_color, parse_paint};
pub use composition::{CompositionEngine, WidgetCompositionSurface};
pub use d2d_headless::{
    D2dHeadlessRenderer, DWriteTextMeasurer, WidgetFontRegistration, is_device_lost_error,
    resolve_asset_uri,
};
pub use layout::{
    ComputedLayout, InteractionState, NodeHitRegion, TextMeasurer, compute_layout,
    compute_layout_with_interaction,
};
pub use spring::{SpringSpec, SpringState, WidgetSpringAnimator};
pub use style_parser::{merge_styles, parse_class_list, resolve_node_style};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum RenderError {
    #[error("Windows graphics API error: {0}")]
    Windows(#[from] windows::core::Error),
    #[error("layout error: {0}")]
    Layout(String),
    #[error("PNG encoding error: {0}")]
    Png(String),
    #[error("renderer error: {0}")]
    Message(String),
}
