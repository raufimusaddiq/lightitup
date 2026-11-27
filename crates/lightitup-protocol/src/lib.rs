//! Shared protocol schemas, manifest structures, Scene IR (`WidgetNode`),
//! datasource specifications, and IPC/process wire types for LightItUp.

pub mod base64;
pub mod manifest;
pub mod rpc;
pub mod scene;
pub mod source;

pub use base64::{decode_b64, encode_b64};
pub use manifest::*;
pub use rpc::*;
pub use scene::*;
pub use source::*;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ProtocolError {
    #[error("failed to parse manifest TOML: {0}")]
    ManifestToml(#[from] toml::de::Error),
    #[error("failed to parse JSON payload: {0}")]
    Json(#[from] serde_json::Error),
    #[error("invalid manifest field `{field}`: {reason}")]
    InvalidManifest { field: String, reason: String },
}
