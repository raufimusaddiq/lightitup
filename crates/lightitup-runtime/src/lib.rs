//! Widget runtime adapters:
//! - Tier 1: Confined QuickJS-NG + `oxc` TSX micro-runtime (`js_runtime`) & derived `script_source`
//! - Tier 2: Polyglot external process NDJSON stdio runtime (`process_runtime`)
//! - Tier 3: Zero-VM declarative JSON/TOML template runtime (`declarative`)

pub mod declarative;
pub mod js_runtime;
pub mod process_runtime;
pub mod script_source;
pub mod transpile;
pub mod webview_host;

pub use declarative::render_declarative_widget;
pub use js_runtime::{
    JsRenderConfig, JsRenderOutput, JsWidgetPool, JsWidgetState, QueuedAction, dispatch_js_event,
    render_js_widget, render_js_widget_with_frame, render_pretranspiled_js_widget,
    render_pretranspiled_js_widget_stateful,
};
pub use process_runtime::{
    PersistentProcessSession, render_process_widget, resolve_process_command,
};
pub use script_source::run_script_transformer;
pub use transpile::transpile_tsx;
pub use webview_host::{
    LazyWebView2Loader, WebView2HostStatus, WebView2ProbeReport, build_webview_bridge_html,
    detect_webview2_runtime, prepare_webview_session,
};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum RuntimeError {
    #[error("TSX/JSX transpile error:\n{0}")]
    Transpile(String),
    #[error("QuickJS execution error: {0}")]
    Js(String),
    #[error("declarative template error: {0}")]
    Declarative(String),
    #[error("process widget error: {0}")]
    Process(String),
    #[error("widget scene JSON error: {0}")]
    Scene(#[from] serde_json::Error),
}
