use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use lightitup_protocol::TopicEnvelope;
use serde_json::Value;

/// Stores latest datasource envelopes alongside per-topic mock overrides and optional TTL expiry.
#[derive(Debug, Default)]
pub struct TopicBus {
    live: BTreeMap<String, TopicEnvelope>,
    ttl_deadlines: BTreeMap<String, Instant>,
    mocks: BTreeMap<String, Value>,
}

impl TopicBus {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn publish(&mut self, env: TopicEnvelope) {
        self.ttl_deadlines.remove(&env.topic);
        self.live.insert(env.topic.clone(), env);
    }

    /// Publishes a pushed topic payload with an optional time-to-live so transient events
    /// automatically expire instead of accumulating in RAM.
    pub fn publish_with_ttl(&mut self, env: TopicEnvelope, ttl_ms: Option<u64>) {
        let topic = env.topic.clone();
        self.live.insert(topic.clone(), env);
        match ttl_ms {
            Some(ms) if ms > 0 => {
                // A huge TTL (e.g. u64::MAX ms) can overflow `Instant`; treating an
                // unrepresentable deadline as "no deadline" keeps it live forever
                // instead of panicking.
                match Instant::now().checked_add(Duration::from_millis(ms)) {
                    Some(deadline) => {
                        self.ttl_deadlines.insert(topic, deadline);
                    }
                    None => {
                        self.ttl_deadlines.remove(&topic);
                    }
                }
            }
            _ => {
                self.ttl_deadlines.remove(&topic);
            }
        }
    }

    /// Removes expired TTL topics and returns the list of expired topic names.
    pub fn prune_expired(&mut self) -> Vec<String> {
        let now = Instant::now();
        let expired: Vec<String> = self
            .ttl_deadlines
            .iter()
            .filter_map(|(k, &deadline)| if now >= deadline { Some(k.clone()) } else { None })
            .collect();
        for k in &expired {
            self.ttl_deadlines.remove(k);
            self.live.remove(k);
        }
        expired
    }

    pub fn set_mock(&mut self, topic: impl Into<String>, data: Value) {
        self.mocks.insert(topic.into(), data);
    }

    pub fn clear_mock(&mut self, topic: &str) {
        self.mocks.remove(topic);
    }

    pub fn clear_all_mocks(&mut self) {
        self.mocks.clear();
    }

    /// Returns a topic's live data or mock override if active.
    pub fn get_data(&self, topic: &str) -> Option<&Value> {
        if let Some(mock) = self.mocks.get(topic) {
            return Some(mock);
        }
        self.live.get(topic).map(|e| &e.data)
    }

    /// Collects all topic payloads into a JSON object map (`mocks` override `live`).
    pub fn snapshot_data_map(&self) -> BTreeMap<String, Value> {
        let mut out = BTreeMap::new();
        for (k, v) in &self.live {
            out.insert(k.clone(), v.data.clone());
        }
        for (k, v) in &self.mocks {
            out.insert(k.clone(), v.clone());
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lightitup_protocol::SourceStatus;
    use serde_json::json;

    #[test]
    fn mock_overrides_live_data_and_restores_on_clear() {
        let mut bus = TopicBus::new();
        bus.publish(TopicEnvelope {
            topic: "system.cpu".into(),
            status: SourceStatus::Ok,
            updated_at_ms: 1,
            latency_ms: 0,
            data: json!({ "usage": 12.0 }),
            error: None,
        });
        assert_eq!(bus.get_data("system.cpu"), Some(&json!({ "usage": 12.0 })));

        bus.set_mock("system.cpu", json!({ "usage": 99.5 }));
        assert_eq!(bus.get_data("system.cpu"), Some(&json!({ "usage": 99.5 })));

        bus.clear_mock("system.cpu");
        assert_eq!(bus.get_data("system.cpu"), Some(&json!({ "usage": 12.0 })));
    }

    #[test]
    fn ttl_expires_pushed_topics_cleanly() {
        let mut bus = TopicBus::new();
        bus.publish_with_ttl(
            TopicEnvelope {
                topic: "push.build".into(),
                status: SourceStatus::Ok,
                updated_at_ms: 1,
                latency_ms: 0,
                data: json!({ "state": "passing" }),
                error: None,
            },
            Some(25),
        );
        assert!(bus.get_data("push.build").is_some());

        std::thread::sleep(Duration::from_millis(40));
        let expired = bus.prune_expired();
        assert_eq!(expired, vec!["push.build".to_string()]);
        assert!(bus.get_data("push.build").is_none());
    }
}
