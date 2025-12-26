use libp2p::{Multiaddr, PeerId};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum BootstrapState {
    #[default]
    NotStarted,
    ConnectingToBootstrap {
        bootstrap_addr: Multiaddr,
    },
    DiscoveringPeers,
    ConnectingToClosest {
        target: usize,
        connected: usize,
    },
    Completed,
    Failed {
        reason: String,
    },
}

#[derive(Debug)]
pub struct BootstrapManager {
    state: BootstrapState,
    target_connections: usize,
}

impl BootstrapManager {
    pub fn new(target_connections: usize) -> Self {
        Self {
            state: BootstrapState::NotStarted,
            target_connections,
        }
    }

    #[must_use]
    pub fn state(&self) -> &BootstrapState {
        &self.state
    }

    pub fn start_connecting(&mut self, bootstrap_addr: Multiaddr) {
        tracing::info!(%bootstrap_addr, "starting bootstrap connection");
        self.state = BootstrapState::ConnectingToBootstrap { bootstrap_addr };
    }

    pub fn bootstrap_connected(&mut self, peer_id: PeerId) {
        if matches!(self.state, BootstrapState::ConnectingToBootstrap { .. }) {
            tracing::info!(%peer_id, "connected to bootstrap peer");
        }
    }

    pub fn start_self_lookup(&mut self) {
        tracing::info!("starting self lookup");
        self.state = BootstrapState::DiscoveringPeers;
    }

    pub fn self_lookup_completed(&mut self, peer_count: usize) {
        tracing::info!(peer_count, "self lookup completed");
        self.state = BootstrapState::ConnectingToClosest {
            target: self.target_connections.min(peer_count),
            connected: 0,
        };
    }

    pub fn peer_connected(&mut self) -> bool {
        if let BootstrapState::ConnectingToClosest { target, connected } = &mut self.state {
            *connected += 1;
            tracing::debug!(
                connected = *connected,
                target = *target,
                "peer connected during bootstrap"
            );
            *connected >= *target
        } else {
            false
        }
    }

    pub fn complete(&mut self) {
        tracing::info!("bootstrap completed");
        self.state = BootstrapState::Completed;
    }

    pub fn fail(&mut self, reason: String) {
        tracing::error!(%reason, "bootstrap failed");
        self.state = BootstrapState::Failed { reason };
    }
}
