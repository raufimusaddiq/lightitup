//! Agent Co-Design control plane: SDK type definitions, headless draft previewer,
//! confined QuickJS-NG Codemode sandbox, and native MCP server (`stdio` + Streamable HTTP).

pub mod codemode;
pub mod mcp;
pub mod preview;

pub use codemode::{
    CodemodeConfig, CodemodeOutput, build_desktop_context, builtin_action_schemas, execute_codemode,
};
pub use mcp::{McpServerConfig, handle_mcp_message, serve_mcp_http, serve_mcp_stdio};
pub use preview::{
    DraftPreviewRequest, DraftPreviewResult, DraftVariant, StateMatrixItem, StateMatrixRequest,
    StateMatrixResult, render_draft_preview, render_state_matrix,
};

pub fn widget_sdk_dts() -> &'static str {
    include_str!("sdk_widget.d.ts")
}

pub fn codemode_sdk_dts() -> &'static str {
    include_str!("sdk_codemode.d.ts")
}

pub fn agent_guide_md() -> &'static str {
    include_str!("sdk_guide.md")
}
