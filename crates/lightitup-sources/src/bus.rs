use std::collections::BTreeMap;

use lightitup_protocol::TopicEnvelope;
use serde_json::Value;

/// Stores latest datasource envelopes alongside per-topic mock overrides for agent testing.
#[derive(Debug, Default)]
pub struct TopicBus {
    live: BTreeMap<String, TopicEnvelope>,
    mocks: BTreeMap<String, Value>,
}

impl TopicBus {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn publish(&mut self, env: TopicEnvelope) {
        self.live.insert(env.topic.clone(), env);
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
}
