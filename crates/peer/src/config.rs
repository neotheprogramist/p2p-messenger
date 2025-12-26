use libp2p::Multiaddr;

use crate::peer::PeerMode;

/// Configuration for 10-peer network
/// k (bucket) = 5, α (parallel) = 2, β (replication) = 3
pub const REPLICATION_FACTOR: usize = 3;
pub const PARALLELISM: usize = 2;
pub const TARGET_CONNECTIONS: usize = 5;

#[derive(Debug, Clone)]
pub struct NetworkConfig {
    pub listen_address: Multiaddr,
    pub bootstrap_address: Option<Multiaddr>,
    pub mode: PeerMode,
    pub identity_path: std::path::PathBuf,
}

impl Default for NetworkConfig {
    fn default() -> Self {
        Self {
            listen_address: "/ip4/0.0.0.0/udp/0/quic-v1".parse().unwrap(),
            bootstrap_address: None,
            mode: PeerMode::Server,
            identity_path: std::path::PathBuf::from("./data/identity.pem"),
        }
    }
}

const SUSPEND_THRESHOLD: u32 = 5;
const EVICT_THRESHOLD: u32 = 15;

#[derive(Debug, Clone)]
pub struct FailureConfig {
    pub suspend_threshold: u32,
    pub evict_threshold: u32,
}

impl Default for FailureConfig {
    fn default() -> Self {
        Self {
            suspend_threshold: SUSPEND_THRESHOLD,
            evict_threshold: EVICT_THRESHOLD,
        }
    }
}
