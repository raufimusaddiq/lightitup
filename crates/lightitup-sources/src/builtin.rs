use std::time::Instant;

use chrono::Local;
use lightitup_protocol::{SourceStatus, TopicEnvelope};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sysinfo::{CpuRefreshKind, MemoryRefreshKind, Networks, RefreshKind, System};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BuiltinTopicMeta {
    pub topic: &'static str,
    pub description: &'static str,
}

/// Lists built-in universal OS telemetry topics available in Milestone 1.
pub fn list_builtin_topics() -> Vec<BuiltinTopicMeta> {
    vec![
        BuiltinTopicMeta {
            topic: "system.time",
            description: "Local clock time, ISO timestamp, and formatted date/time strings",
        },
        BuiltinTopicMeta {
            topic: "system.cpu",
            description: "Total CPU usage percentage, core count, and per-core usage",
        },
        BuiltinTopicMeta {
            topic: "system.memory",
            description: "Physical RAM used/total bytes, GB, and percentage",
        },
        BuiltinTopicMeta {
            topic: "system.network",
            description: "Active network interface rx/tx byte counters",
        },
    ]
}

/// Stateful collector for built-in OS telemetry so CPU/network deltas stay accurate.
pub struct BuiltinCollector {
    sys: System,
    networks: Networks,
    cpu_primed: bool,
}

impl Default for BuiltinCollector {
    fn default() -> Self {
        Self::new()
    }
}

impl BuiltinCollector {
    pub fn new() -> Self {
        let sys = System::new_with_specifics(
            RefreshKind::nothing()
                .with_cpu(CpuRefreshKind::everything())
                .with_memory(MemoryRefreshKind::everything()),
        )
        .expect("failed to initialize sysinfo System");
        let networks =
            Networks::new_with_refreshed_list().expect("failed to initialize sysinfo Networks");
        Self {
            sys,
            networks,
            cpu_primed: false,
        }
    }

    pub fn read(&mut self, topic: &str) -> TopicEnvelope {
        let start = Instant::now();
        let now_ms = Local::now().timestamp_millis();

        match topic {
            "system.time" => {
                let now = Local::now();
                let data = json!({
                    "iso": now.to_rfc3339(),
                    "unixMs": now.timestamp_millis(),
                    "hour": now.format("%H").to_string(),
                    "minute": now.format("%M").to_string(),
                    "second": now.format("%S").to_string(),
                    "weekday": now.format("%A").to_string(),
                    "weekdayShort": now.format("%a").to_string(),
                    "dateDisplay": now.format("%a · %b %e").to_string(),
                    "timeHm": now.format("%H:%M").to_string(),
                    "timeHms": now.format("%H:%M:%S").to_string(),
                });
                TopicEnvelope {
                    topic: topic.into(),
                    status: SourceStatus::Ok,
                    updated_at_ms: now_ms,
                    latency_ms: start.elapsed().as_millis() as u64,
                    data,
                    error: None,
                }
            }
            "system.cpu" => {
                if !self.cpu_primed {
                    std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
                    self.cpu_primed = true;
                }
                self.sys.refresh_cpu_usage();
                let usage = (self.sys.global_cpu_usage() * 10.0).round() / 10.0;
                let cores: Vec<f32> = self
                    .sys
                    .cpus()
                    .iter()
                    .map(|c| (c.usage() * 10.0).round() / 10.0)
                    .collect();
                let brand = self
                    .sys
                    .cpus()
                    .first()
                    .map(|c| c.brand().trim().to_string())
                    .unwrap_or_default();
                TopicEnvelope {
                    topic: topic.into(),
                    status: SourceStatus::Ok,
                    updated_at_ms: now_ms,
                    latency_ms: start.elapsed().as_millis() as u64,
                    data: json!({
                        "usage": usage,
                        "coreCount": cores.len(),
                        "cores": cores,
                        "brand": brand,
                    }),
                    error: None,
                }
            }
            "system.memory" => {
                self.sys.refresh_memory();
                let total = self.sys.total_memory();
                let used = self.sys.used_memory();
                let pct = if total > 0 {
                    ((used as f64 / total as f64) * 1000.0).round() / 10.0
                } else {
                    0.0
                };
                const GB: f64 = 1024.0 * 1024.0 * 1024.0;
                TopicEnvelope {
                    topic: topic.into(),
                    status: SourceStatus::Ok,
                    updated_at_ms: now_ms,
                    latency_ms: start.elapsed().as_millis() as u64,
                    data: json!({
                        "usedBytes": used,
                        "totalBytes": total,
                        "usagePercent": pct,
                        "usedGb": ((used as f64 / GB) * 100.0).round() / 100.0,
                        "totalGb": ((total as f64 / GB) * 100.0).round() / 100.0,
                    }),
                    error: None,
                }
            }
            "system.network" => {
                self.networks.refresh(true);
                let mut total_rx = 0u64;
                let mut total_tx = 0u64;
                let interfaces: Vec<_> = self
                    .networks
                    .iter()
                    .map(|(name, net)| {
                        total_rx = total_rx.saturating_add(net.total_received());
                        total_tx = total_tx.saturating_add(net.total_transmitted());
                        json!({
                            "name": name,
                            "rxBytes": net.received(),
                            "txBytes": net.transmitted(),
                            "totalRxBytes": net.total_received(),
                            "totalTxBytes": net.total_transmitted(),
                        })
                    })
                    .collect();
                TopicEnvelope {
                    topic: topic.into(),
                    status: SourceStatus::Ok,
                    updated_at_ms: now_ms,
                    latency_ms: start.elapsed().as_millis() as u64,
                    data: json!({
                        "totalRxBytes": total_rx,
                        "totalTxBytes": total_tx,
                        "interfaces": interfaces,
                    }),
                    error: None,
                }
            }
            other => TopicEnvelope {
                topic: other.into(),
                status: SourceStatus::Unavailable,
                updated_at_ms: now_ms,
                latency_ms: start.elapsed().as_millis() as u64,
                data: serde_json::Value::Null,
                error: Some(format!("unknown builtin topic `{other}`")),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_builtin_time_cpu_and_memory() {
        let mut collector = BuiltinCollector::new();
        let time_env = collector.read("system.time");
        assert_eq!(time_env.status, SourceStatus::Ok);
        assert!(time_env.data["timeHm"].as_str().is_some());

        let cpu_env = collector.read("system.cpu");
        assert_eq!(cpu_env.status, SourceStatus::Ok);
        assert!(cpu_env.data["coreCount"].as_u64().unwrap_or(0) >= 1);

        let mem_env = collector.read("system.memory");
        assert_eq!(mem_env.status, SourceStatus::Ok);
        assert!(mem_env.data["totalBytes"].as_u64().unwrap_or(0) > 0);
    }
}
