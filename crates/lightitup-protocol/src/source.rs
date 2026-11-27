use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SourceSpec {
    Builtin {
        id: String,
        topic: String,
        #[serde(default)]
        interval_ms: Option<u64>,
    },
    Http {
        id: String,
        url: String,
        #[serde(default = "default_get")]
        method: String,
        #[serde(default)]
        headers: BTreeMap<String, String>,
        #[serde(default = "default_poll_ms")]
        interval_ms: u64,
        #[serde(default)]
        parser: Option<String>,
    },
    Stream {
        id: String,
        url: String,
        #[serde(default = "default_stream_protocol")]
        protocol: String,
        #[serde(default)]
        parser: Option<String>,
    },
    Fs {
        id: String,
        path: String,
        #[serde(default = "default_raw")]
        parser: String,
        #[serde(default)]
        query: Option<String>,
    },
    Shm {
        id: String,
        name: String,
        #[serde(default)]
        max_bytes: Option<usize>,
        #[serde(default = "default_shm_ms")]
        interval_ms: u64,
    },
    Script {
        id: String,
        entry: String,
        #[serde(default)]
        inputs: Vec<String>,
    },
    Command {
        id: String,
        cmd: Vec<String>,
        #[serde(default = "default_poll_ms")]
        interval_ms: u64,
        #[serde(default = "default_raw")]
        parser: String,
        #[serde(default)]
        streaming: bool,
    },
    Push {
        id: String,
        #[serde(default)]
        ttl_ms: Option<u64>,
        #[serde(default)]
        persist: bool,
    },
}

fn default_get() -> String {
    "GET".to_string()
}

fn default_poll_ms() -> u64 {
    5000
}

fn default_shm_ms() -> u64 {
    250
}

fn default_stream_protocol() -> String {
    "ws".to_string()
}

fn default_raw() -> String {
    "raw".to_string()
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum SourceStatus {
    #[default]
    Ok,
    Pending,
    Error,
    Unavailable,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TopicEnvelope {
    pub topic: String,
    pub status: SourceStatus,
    pub updated_at_ms: i64,
    pub latency_ms: u64,
    pub data: Value,
    #[serde(default)]
    pub error: Option<String>,
}
