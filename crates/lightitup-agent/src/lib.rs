//! Agent-facing SDK type definitions, guide docs, MCP & Codemode scaffolding.

pub fn widget_sdk_dts() -> &'static str {
    include_str!("sdk_widget.d.ts")
}

pub fn codemode_sdk_dts() -> &'static str {
    include_str!("sdk_codemode.d.ts")
}

pub fn agent_guide_md() -> &'static str {
    include_str!("sdk_guide.md")
}
