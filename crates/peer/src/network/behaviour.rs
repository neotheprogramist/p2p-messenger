use libp2p::{PeerId, autonat, dcutr, gossipsub, identify, kad, relay, swarm::NetworkBehaviour};

use crate::config::{PARALLELISM, REPLICATION_FACTOR};

pub const PROTOCOL_VERSION: &str = "/p2p-messenger/1.0.0";
pub const PEER_EVENTS_TOPIC: &str = "/p2p-messenger/peer-events/1.0.0";

#[derive(NetworkBehaviour)]
pub struct DhtBehaviour {
    pub kademlia: kad::Behaviour<kad::store::MemoryStore>,
    pub gossipsub: gossipsub::Behaviour,
    pub relay_client: relay::client::Behaviour,
    pub relay_server: relay::Behaviour,
    pub dcutr: dcutr::Behaviour,
    pub autonat: autonat::Behaviour,
    pub identify: identify::Behaviour,
}

impl DhtBehaviour {
    pub fn new(
        local_peer_id: PeerId,
        keypair: &libp2p::identity::Keypair,
        relay_client: relay::client::Behaviour,
    ) -> Self {
        Self {
            kademlia: Self::build_kademlia(local_peer_id),
            gossipsub: gossipsub::Behaviour::new(
                gossipsub::MessageAuthenticity::Signed(keypair.clone()),
                Default::default(),
            )
            .expect("valid gossipsub behaviour"),
            relay_client,
            relay_server: relay::Behaviour::new(local_peer_id, Default::default()),
            dcutr: dcutr::Behaviour::new(local_peer_id),
            autonat: autonat::Behaviour::new(local_peer_id, Default::default()),
            identify: identify::Behaviour::new(identify::Config::new(
                PROTOCOL_VERSION.to_string(),
                keypair.public(),
            )),
        }
    }

    fn build_kademlia(local_peer_id: PeerId) -> kad::Behaviour<kad::store::MemoryStore> {
        let store = kad::store::MemoryStore::new(local_peer_id);

        // Configuration for 10-peer network: k=5, α=2, β=3
        let config = kad::Config::new(kad::PROTOCOL_NAME)
            .set_replication_factor(std::num::NonZeroUsize::new(REPLICATION_FACTOR).unwrap())
            .set_parallelism(std::num::NonZeroUsize::new(PARALLELISM).unwrap())
            .disjoint_query_paths(true)
            .to_owned();

        kad::Behaviour::with_config(local_peer_id, store, config)
    }

    pub fn subscribe_to_peer_events(&mut self) -> Result<bool, gossipsub::SubscriptionError> {
        let topic = gossipsub::IdentTopic::new(PEER_EVENTS_TOPIC);
        self.gossipsub.subscribe(&topic)
    }
}
