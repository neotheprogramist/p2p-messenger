use libp2p::{Multiaddr, PeerId};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum NatStatus {
    #[default]
    Unknown,
    Public {
        observed_addr: Multiaddr,
    },
    Private,
}

#[derive(Debug, Default)]
pub struct NatManager {
    status: NatStatus,
}

impl NatManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_public(&mut self, observed_addr: Multiaddr) {
        tracing::info!(%observed_addr, "NAT status: public");
        self.status = NatStatus::Public { observed_addr };
    }

    pub fn set_private(&mut self) {
        tracing::info!("NAT status: private");
        self.status = NatStatus::Private;
    }

    pub fn hole_punch_succeeded(&mut self, remote_peer_id: PeerId) {
        tracing::info!(%remote_peer_id, "hole punch succeeded");
    }

    pub fn hole_punch_failed(&mut self, remote_peer_id: PeerId, reason: String) {
        tracing::warn!(%remote_peer_id, %reason, "hole punch failed");
    }
}
