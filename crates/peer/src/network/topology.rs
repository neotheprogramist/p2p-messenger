use std::collections::{HashMap, HashSet};

use libp2p::{Multiaddr, PeerId};

#[derive(Debug, Default)]
pub struct TopologyTracker {
    connected_peers: HashSet<PeerId>,
    peer_addresses: HashMap<PeerId, Vec<Multiaddr>>,
    known_relays: HashSet<PeerId>,
}

impl TopologyTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_connection(&mut self, peer_id: PeerId) -> bool {
        let is_new = self.connected_peers.insert(peer_id);
        if is_new {
            tracing::debug!(%peer_id, "peer connected");
        }
        is_new
    }

    pub fn remove_connection(&mut self, peer_id: &PeerId) -> bool {
        let was_present = self.connected_peers.remove(peer_id);
        if was_present {
            tracing::debug!(%peer_id, "peer disconnected");
        }
        was_present
    }

    pub fn add_peer_address(&mut self, peer_id: PeerId, addr: Multiaddr) {
        self.peer_addresses.entry(peer_id).or_default().push(addr);
    }

    pub fn add_relay(&mut self, peer_id: PeerId) {
        self.known_relays.insert(peer_id);
        tracing::debug!(%peer_id, "relay discovered");
    }

    pub fn is_connected(&self, peer_id: &PeerId) -> bool {
        self.connected_peers.contains(peer_id)
    }

    #[must_use]
    pub fn connected_count(&self) -> usize {
        self.connected_peers.len()
    }

    pub fn connected_peers(&self) -> impl Iterator<Item = &PeerId> {
        self.connected_peers.iter()
    }

    pub fn known_relays(&self) -> impl Iterator<Item = &PeerId> {
        self.known_relays.iter()
    }

    #[must_use]
    pub fn get_peer_addresses(&self, peer_id: &PeerId) -> Option<&Vec<Multiaddr>> {
        self.peer_addresses.get(peer_id)
    }
}
