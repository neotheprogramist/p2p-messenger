use libp2p::PeerId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum PeerEvent {
    Unreachable {
        peer_id: PeerId,
        reporter_id: PeerId,
        timestamp_ms: u64,
        failure_count: u32,
    },
}

impl PeerEvent {
    pub fn unreachable(peer_id: PeerId, reporter_id: PeerId, failure_count: u32) -> Self {
        let timestamp_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;

        Self::Unreachable {
            peer_id,
            reporter_id,
            timestamp_ms,
            failure_count,
        }
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, serde_json::Error> {
        serde_json::to_vec(self)
    }

    pub fn from_bytes(data: &[u8]) -> Result<Self, serde_json::Error> {
        serde_json::from_slice(data)
    }

    pub fn peer_id(&self) -> PeerId {
        match self {
            Self::Unreachable { peer_id, .. } => *peer_id,
        }
    }
}
