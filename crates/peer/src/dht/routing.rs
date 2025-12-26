use std::collections::HashMap;

use libp2p::PeerId;

use crate::config::FailureConfig;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoutingAction {
    Added,
    Removed,
    Evicted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureStatus {
    Continue,
    Suspend,
    Evict,
}

#[derive(Debug)]
pub struct FailureTracker {
    failures: HashMap<PeerId, u32>,
    config: FailureConfig,
}

impl FailureTracker {
    pub fn new(config: FailureConfig) -> Self {
        Self {
            failures: HashMap::new(),
            config,
        }
    }

    pub fn record_failure(&mut self, peer_id: PeerId) -> FailureStatus {
        let count = self.failures.entry(peer_id).or_insert(0);
        *count += 1;

        tracing::debug!(%peer_id, failure_count = *count, "recorded failure");

        if *count >= self.config.evict_threshold {
            FailureStatus::Evict
        } else if *count >= self.config.suspend_threshold {
            FailureStatus::Suspend
        } else {
            FailureStatus::Continue
        }
    }

    pub fn record_success(&mut self, peer_id: &PeerId) {
        if self.failures.remove(peer_id).is_some() {
            tracing::debug!(%peer_id, "cleared failure count on success");
        }
    }

    pub fn failure_count(&self, peer_id: &PeerId) -> u32 {
        self.failures.get(peer_id).copied().unwrap_or(0)
    }

    pub fn clear(&mut self, peer_id: &PeerId) {
        self.failures.remove(peer_id);
    }
}
