//! Universal datasource topic bus, mock overrides, native Windows builtin telemetry,
//! filesystem (`fs`), WinHTTP (`http` + DPAPI secret interpolation), Windows shared memory (`shm`),
//! structured `argv` command runners (`command`), and bidirectional custom actions.

pub mod actions;
pub mod audio_fft;
pub mod builtin;
pub mod bus;
pub mod command_source;
pub mod fs_source;
pub mod http_source;
pub mod shm_source;
pub mod stream_source;
pub mod vault;
pub mod win_sensors;

pub use actions::execute_action;
pub use audio_fft::{AudioFftMonitor, compute_fft_bands, read_audio_fft};
pub use builtin::{BuiltinCollector, BuiltinTopicMeta, is_builtin_topic, list_builtin_topics};
pub use bus::TopicBus;
pub use command_source::run_command_source;
pub use fs_source::{read_fs_source, resolve_source_path};
pub use http_source::{fetch_http_source, fetch_http_source_with_vault};
pub use lightitup_protocol::{decode_b64, encode_b64};
pub use shm_source::read_shm_source;
pub use stream_source::{StreamMessage, spawn_stream_task, test_stream_source};
pub use vault::SecretVault;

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
pub fn evaluate_source_spec(
    spec: &SourceSpec,
    collector: &mut BuiltinCollector,
    base_dir: Option<&Path>,
) -> TopicEnvelope {
    evaluate_source_spec_with_vault(spec, collector, base_dir, None)
}

/// Evaluates a single `SourceSpec` synchronously, resolving `${secret:...}` tokens via `vault`.
pub fn evaluate_source_spec_with_vault(
    spec: &SourceSpec,
    collector: &mut BuiltinCollector,
    base_dir: Option<&Path>,
    vault: Option<&SecretVault>,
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
        } => fetch_http_source_with_vault(id, url, method, headers, parser.as_deref(), vault),
        SourceSpec::Shm {
            id,
            name,
            max_bytes,
            ..
        } => read_shm_source(id, name, *max_bytes),
        SourceSpec::Command {
            id, cmd, parser, ..
        } => run_command_source(id, cmd, parser, base_dir, 4000),
        other => TopicEnvelope {
            topic: source_topic_name(other).to_string(),
            status: SourceStatus::Unavailable,
            updated_at_ms: Local::now().timestamp_millis(),
            latency_ms: 0,
            data: Value::Null,
            error: Some("datasource kind handled by live daemon runtime loop".into()),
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

/// Loads a shared standalone datasource manifest from `<sources_dir>/<id>/source.toml` or `<sources_dir>/<id>.toml`.
pub fn load_shared_source_spec(sources_dir: &Path, id: &str) -> Option<SourceSpec> {
    let candidates = [
        sources_dir.join(id).join("source.toml"),
        sources_dir.join(format!("{id}.toml")),
    ];
    for p in candidates {
        if let Ok(raw) = std::fs::read_to_string(&p)
            && let Ok(spec) = toml::from_str::<SourceSpec>(&raw)
        {
            return Some(spec);
        }
    }
    None
}
