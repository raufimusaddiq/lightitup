//! Universal datasource topic bus, mock overrides, and native Windows builtin telemetry.

pub mod builtin;
pub mod bus;

pub use builtin::{BuiltinCollector, BuiltinTopicMeta, list_builtin_topics};
pub use bus::TopicBus;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum SourceError {
    #[error("unknown datasource topic `{0}`")]
    UnknownTopic(String),
    #[error("invalid mock payload: {0}")]
    InvalidMock(String),
}
