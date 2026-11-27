//! Widget runtime adapters (confined QuickJS-NG + `oxc` TSX micro-runtime).

pub mod js_runtime;
pub mod transpile;

pub use js_runtime::{JsRenderConfig, JsRenderOutput, render_js_widget};
pub use transpile::transpile_tsx;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum RuntimeError {
    #[error("TSX/JSX transpile error:\n{0}")]
    Transpile(String),
    #[error("QuickJS execution error: {0}")]
    Js(String),
    #[error("widget scene JSON error: {0}")]
    Scene(#[from] serde_json::Error),
}
