use libp2p::PeerId;

#[derive(Debug, Default)]
pub struct CircuitManager {
    active_relay: Option<PeerId>,
    requesting: bool,
}

impl CircuitManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn has_active_reservation(&self) -> bool {
        self.active_relay.is_some()
    }

    pub fn start_reservation(&mut self, relay_peer_id: PeerId) {
        tracing::info!(%relay_peer_id, "requesting relay reservation");
        self.requesting = true;
    }

    pub fn reservation_accepted(&mut self, relay_peer_id: PeerId) {
        tracing::info!(%relay_peer_id, "relay reservation accepted");
        self.active_relay = Some(relay_peer_id);
        self.requesting = false;
    }

    pub fn release_reservation(&mut self) {
        if let Some(relay_peer_id) = self.active_relay.take() {
            tracing::info!(%relay_peer_id, "releasing relay reservation");
        }
    }
}
