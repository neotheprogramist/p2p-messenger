use libp2p::{Multiaddr, PeerId};

use crate::{dht::RoutingAction, relay::NatStatus};

pub fn log_peer_started(peer_id: &PeerId, listen_addr: &Multiaddr) {
    tracing::info!(
        %peer_id,
        %listen_addr,
        "peer started"
    );
}

pub fn log_peer_stopped(peer_id: &PeerId) {
    tracing::info!(%peer_id, "peer stopped");
}

/// Role in connection establishment
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionRole {
    /// We initiated the connection (dialed the remote peer)
    Dialer,
    /// Remote peer initiated the connection (dialed us)
    Listener,
}

impl std::fmt::Display for ConnectionRole {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConnectionRole::Dialer => write!(f, "dialer"),
            ConnectionRole::Listener => write!(f, "listener"),
        }
    }
}

pub fn log_connection_established(
    local_peer_id: &PeerId,
    remote_peer_id: &PeerId,
    role: ConnectionRole,
    endpoint: &str,
    num_established: u32,
) {
    tracing::info!(
        local = %local_peer_id,
        remote = %remote_peer_id,
        role = %role,
        endpoint,
        num_established,
        "connection established"
    );
}

pub fn log_connection_closed(
    local_peer_id: &PeerId,
    remote_peer_id: &PeerId,
    num_established: u32,
    cause: Option<&str>,
) {
    tracing::info!(
        local = %local_peer_id,
        remote = %remote_peer_id,
        num_established,
        cause = cause.unwrap_or("graceful"),
        "connection closed"
    );
}

pub fn log_routing_table_updated(
    peer_id: &PeerId,
    action: RoutingAction,
    routing_table_size: usize,
) {
    tracing::info!(
        %peer_id,
        action = ?action,
        routing_table_size,
        "routing table updated"
    );
}

pub fn log_nat_status_detected(peer_id: &PeerId, status: &NatStatus) {
    match status {
        NatStatus::Unknown => {
            tracing::debug!(%peer_id, status = "unknown", "NAT status");
        }
        NatStatus::Public { observed_addr } => {
            tracing::info!(%peer_id, status = "public", %observed_addr, "NAT status");
        }
        NatStatus::Private => {
            tracing::info!(%peer_id, status = "private", "NAT status");
        }
    }
}

pub fn log_relay_reservation_requested(local_peer_id: &PeerId, relay_peer_id: &PeerId) {
    tracing::info!(
        local = %local_peer_id,
        relay = %relay_peer_id,
        "relay reservation requested"
    );
}

pub fn log_relay_reservation_accepted(local_peer_id: &PeerId, relay_peer_id: &PeerId) {
    tracing::info!(
        local = %local_peer_id,
        relay = %relay_peer_id,
        "relay reservation accepted"
    );
}

pub fn log_hole_punch_result(local_peer_id: &PeerId, remote_peer_id: &PeerId, success: bool) {
    if success {
        tracing::info!(
            local = %local_peer_id,
            remote = %remote_peer_id,
            "hole punch succeeded"
        );
    } else {
        tracing::warn!(
            local = %local_peer_id,
            remote = %remote_peer_id,
            "hole punch failed"
        );
    }
}

pub fn log_gossip_message_received(local_peer_id: &PeerId, source: &PeerId, topic: &str) {
    tracing::debug!(
        local = %local_peer_id,
        source = %source,
        topic,
        "gossip message received"
    );
}

pub fn log_peer_unreachable_broadcast(local_peer_id: &PeerId, unreachable_peer_id: &PeerId) {
    tracing::warn!(
        local = %local_peer_id,
        unreachable = %unreachable_peer_id,
        "broadcasting peer unreachable"
    );
}

pub fn log_topology_snapshot(
    local_peer_id: &PeerId,
    connected_count: usize,
    routing_table_size: usize,
    known_relays: usize,
) {
    tracing::info!(
        %local_peer_id,
        connected_count,
        routing_table_size,
        known_relays,
        "topology snapshot"
    );
}

/// Log the full list of connected peers for precise topology reconstruction.
/// Called after each connection change.
pub fn log_connected_peers(local_peer_id: &PeerId, connected_peers: &[PeerId]) {
    let peers_str: Vec<String> = connected_peers.iter().map(|p| p.to_string()).collect();
    tracing::info!(
        %local_peer_id,
        connected_peers = ?peers_str,
        peer_count = connected_peers.len(),
        "connected peers"
    );
}
