use libp2p::{
    Multiaddr, PeerId, autonat, dcutr, gossipsub, identify, kad, relay, swarm::SwarmEvent,
};

use super::behaviour::DhtBehaviourEvent;

#[derive(Debug)]
pub enum NetworkEvent {
    ConnectionEstablished {
        peer_id: PeerId,
        endpoint: libp2p::core::ConnectedPoint,
        num_established: u32,
    },
    ConnectionClosed {
        peer_id: PeerId,
        num_established: u32,
        cause: Option<String>,
    },
    IncomingConnection {
        local_addr: Multiaddr,
        send_back_addr: Multiaddr,
    },
    OutgoingConnectionError {
        peer_id: Option<PeerId>,
        error: String,
    },
    NewListenAddr {
        address: Multiaddr,
    },
    ExpiredListenAddr {
        address: Multiaddr,
    },
    Behaviour(Box<BehaviourEvent>),
    Other,
}

#[derive(Debug)]
pub enum BehaviourEvent {
    Kademlia(kad::Event),
    Gossipsub(gossipsub::Event),
    RelayClient(relay::client::Event),
    RelayServer(relay::Event),
    Dcutr(dcutr::Event),
    Autonat(autonat::Event),
    Identify(Box<identify::Event>),
}

impl From<SwarmEvent<DhtBehaviourEvent>> for NetworkEvent {
    fn from(event: SwarmEvent<DhtBehaviourEvent>) -> Self {
        match event {
            SwarmEvent::ConnectionEstablished {
                peer_id,
                endpoint,
                num_established,
                ..
            } => NetworkEvent::ConnectionEstablished {
                peer_id,
                endpoint,
                num_established: num_established.get(),
            },
            SwarmEvent::ConnectionClosed {
                peer_id,
                num_established,
                cause,
                ..
            } => NetworkEvent::ConnectionClosed {
                peer_id,
                num_established,
                cause: cause.map(|e| e.to_string()),
            },
            SwarmEvent::IncomingConnection {
                local_addr,
                send_back_addr,
                ..
            } => NetworkEvent::IncomingConnection {
                local_addr,
                send_back_addr,
            },
            SwarmEvent::OutgoingConnectionError { peer_id, error, .. } => {
                NetworkEvent::OutgoingConnectionError {
                    peer_id,
                    error: error.to_string(),
                }
            }
            SwarmEvent::NewListenAddr { address, .. } => NetworkEvent::NewListenAddr { address },
            SwarmEvent::ExpiredListenAddr { address, .. } => {
                NetworkEvent::ExpiredListenAddr { address }
            }
            SwarmEvent::Behaviour(behaviour_event) => {
                NetworkEvent::Behaviour(Box::new(behaviour_event.into()))
            }
            _ => NetworkEvent::Other,
        }
    }
}

impl From<DhtBehaviourEvent> for BehaviourEvent {
    fn from(event: DhtBehaviourEvent) -> Self {
        match event {
            DhtBehaviourEvent::Kademlia(e) => BehaviourEvent::Kademlia(e),
            DhtBehaviourEvent::Gossipsub(e) => BehaviourEvent::Gossipsub(e),
            DhtBehaviourEvent::RelayClient(e) => BehaviourEvent::RelayClient(e),
            DhtBehaviourEvent::RelayServer(e) => BehaviourEvent::RelayServer(e),
            DhtBehaviourEvent::Dcutr(e) => BehaviourEvent::Dcutr(e),
            DhtBehaviourEvent::Autonat(e) => BehaviourEvent::Autonat(e),
            DhtBehaviourEvent::Identify(e) => BehaviourEvent::Identify(Box::new(e)),
        }
    }
}
