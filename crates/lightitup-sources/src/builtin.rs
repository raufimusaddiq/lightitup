use std::time::Instant;

use chrono::Local;
use lightitup_protocol::{SourceStatus, TopicEnvelope};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sysinfo::{CpuRefreshKind, Disks, MemoryRefreshKind, Networks, RefreshKind, System};

use crate::audio_fft::read_audio_fft;
use crate::win_sensors::{
    read_battery_status, read_bluetooth_status, read_display_brightness, read_foreground_window,
    read_gpu_status, read_master_volume, read_media_now_playing, read_recycle_bin,
    read_wifi_status,
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BuiltinTopicMeta {
    pub topic: &'static str,
    pub description: &'static str,
}

/// Lists built-in universal OS telemetry topics available on Windows.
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
            topic: "system.disk",
            description: "Mounted volume free/total GB and disk utilization percentage",
        },
        BuiltinTopicMeta {
            topic: "system.network",
            description: "Active network interface rx/tx byte counters",
        },
        BuiltinTopicMeta {
            topic: "system.battery",
            description: "AC power online state, charging status, and battery percentage",
        },
        BuiltinTopicMeta {
            topic: "system.gpu",
            description: "Primary DXGI display adapter name and dedicated local VRAM usage/budget",
        },
        BuiltinTopicMeta {
            topic: "audio.volume",
            description: "Master Windows CoreAudio volume scalar/percent and mute state",
        },
        BuiltinTopicMeta {
            topic: "audio.fft",
            description: "Live 16-band WASAPI loopback audio spectrum energy, peak, and RMS",
        },
        BuiltinTopicMeta {
            topic: "display.brightness",
            description: "Primary physical monitor DDC/CI brightness percentage",
        },
        BuiltinTopicMeta {
            topic: "media.now_playing",
            description: "Active Windows SMTC media session track title, artist, album, thumbnail, and playback status",
        },
        BuiltinTopicMeta {
            topic: "os.window",
            description: "Active foreground window HWND and title",
        },
        BuiltinTopicMeta {
            topic: "os.recycle_bin",
            description: "Windows Recycle Bin item count and byte size",
        },
        BuiltinTopicMeta {
            topic: "os.wifi",
            description: "Connected Wi-Fi SSID, signal strength percentage, and adapter name",
        },
        BuiltinTopicMeta {
            topic: "os.bluetooth",
            description: "Bluetooth radio presence, paired devices, and active connection count",
        },
    ]
}

/// Returns `true` if `topic` is served natively by `BuiltinCollector`.
pub fn is_builtin_topic(topic: &str) -> bool {
    list_builtin_topics().iter().any(|t| t.topic == topic)
}

/// Stateful collector for built-in OS telemetry so CPU/network/disk deltas stay accurate.
pub struct BuiltinCollector {
    sys: System,
    networks: Networks,
    disks: Disks,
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
        let disks = Disks::new_with_refreshed_list().expect("failed to initialize sysinfo Disks");
        Self {
            sys,
            networks,
            disks,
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
            "system.disk" => {
                self.disks.refresh(true);
                const GB: f64 = 1024.0 * 1024.0 * 1024.0;
                let volumes: Vec<_> = self
                    .disks
                    .iter()
                    .map(|d| {
                        let total = d.total_space();
                        let avail = d.available_space();
                        let used = total.saturating_sub(avail);
                        let pct = if total > 0 {
                            ((used as f64 / total as f64) * 1000.0).round() / 10.0
                        } else {
                            0.0
                        };
                        json!({
                            "mount": d.mount_point().to_string_lossy(),
                            "name": d.name().to_string_lossy(),
                            "totalGb": ((total as f64 / GB) * 10.0).round() / 10.0,
                            "freeGb": ((avail as f64 / GB) * 10.0).round() / 10.0,
                            "usagePercent": pct,
                        })
                    })
                    .collect();
                TopicEnvelope {
                    topic: topic.into(),
                    status: SourceStatus::Ok,
                    updated_at_ms: now_ms,
                    latency_ms: start.elapsed().as_millis() as u64,
                    data: json!({ "volumes": volumes }),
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
            "system.battery" => read_battery_status(),
            "system.gpu" => read_gpu_status(),
            "audio.volume" => read_master_volume(),
            "audio.fft" => read_audio_fft(),
            "display.brightness" => read_display_brightness(),
            "media.now_playing" => read_media_now_playing(),
            "os.window" => read_foreground_window(),
            "os.recycle_bin" => read_recycle_bin(),
            "os.wifi" => read_wifi_status(),
            "os.bluetooth" => read_bluetooth_status(),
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
    fn reads_builtin_time_cpu_memory_disk_battery_and_os_sensors() {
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

        let disk_env = collector.read("system.disk");
        assert_eq!(disk_env.status, SourceStatus::Ok);
        assert!(!disk_env.data["volumes"].as_array().unwrap().is_empty());

        let bat_env = collector.read("system.battery");
        assert_eq!(bat_env.status, SourceStatus::Ok);

        let win_env = collector.read("os.window");
        assert_eq!(win_env.status, SourceStatus::Ok);

        let rb_env = collector.read("os.recycle_bin");
        assert_eq!(rb_env.status, SourceStatus::Ok);
    }
}
