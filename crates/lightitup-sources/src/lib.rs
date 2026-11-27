//! Universal datasource topic bus, mock overrides, native Windows builtin telemetry,
//! filesystem (`fs`) datasources, and native WinHTTP (`http`) datasources.

pub mod builtin;
pub mod bus;
pub mod fs_source;
pub mod http_source;
pub mod vault;

pub use builtin::{BuiltinCollector, BuiltinTopicMeta, list_builtin_topics};
pub use bus::TopicBus;
pub use fs_source::{read_fs_source, resolve_source_path};
pub use http_source::fetch_http_source;
pub use vault::{SecretVault, decode_b64, encode_b64};

use std::path::Path;

use chrono::Local;
use lightitup_protocol::{SourceSpec, SourceStatus, TopicEnvelope};
use serde_json::Value;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SourceError {
    #[error("unknown datasource topic `{0}`")]
    UnknownTopic(String),
    #[error("invalid mock payload: {0}")]
    InvalidMock(String),
}

/// Evaluates a single `SourceSpec` synchronously into a canonical `TopicEnvelope`.
///
/// For `SourceSpec::Builtin`, publishes under `topic` (e.g. `"system.cpu"`).
/// For custom sources (`fs`, `http`, ...), publishes under `id` (e.g. `"todos"`, `"ollama"`).
pub fn evaluate_source_spec(
    spec: &SourceSpec,
    collector: &mut BuiltinCollector,
    base_dir: Option<&Path>,
) -> TopicEnvelope {
    match spec {
        SourceSpec::Builtin { topic, .. } => collector.read(topic),
        SourceSpec::Fs {
            id, path, parser, ..
        } => read_fs_source(id, path, parser, base_dir),
        SourceSpec::Http {
            id,
            url,
            method,
            headers,
            parser,
            ..
        } => fetch_http_source(id, url, method, headers, parser.as_deref()),
        other => TopicEnvelope {
            topic: source_topic_name(other).to_string(),
            status: SourceStatus::Unavailable,
            updated_at_ms: Local::now().timestamp_millis(),
            latency_ms: 0,
            data: Value::Null,
            error: Some("datasource kind scheduled for Milestone 3".into()),
        },
    }
}

pub fn source_topic_name(spec: &SourceSpec) -> &str {
    match spec {
        SourceSpec::Builtin { topic, .. } => topic.as_str(),
        SourceSpec::Http { id, .. }
        | SourceSpec::Stream { id, .. }
        | SourceSpec::Fs { id, .. }
        | SourceSpec::Shm { id, .. }
        | SourceSpec::Script { id, .. }
        | SourceSpec::Command { id, .. }
        | SourceSpec::Push { id, .. } => id.as_str(),
    }
}
