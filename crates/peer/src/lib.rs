pub mod config;
pub mod dht;
pub mod error;
pub mod gossip;
pub mod logging;
pub mod network;
pub mod peer;
pub mod relay;
pub mod shutdown;

use std::collections::HashSet;

use config::{FailureConfig, NetworkConfig, TARGET_CONNECTIONS};
use dht::{BootstrapManager, BootstrapState, DiscoveryManager, FailureStatus, FailureTracker};
use error::DhtError;
use futures::StreamExt;
use gossip::PeerEvent;
use libp2p::{
    PeerId, Swarm, SwarmBuilder, autonat, gossipsub, identify, kad, relay as libp2p_relay,
    swarm::SwarmEvent,
};
use network::{DhtBehaviour, DhtBehaviourEvent, NetworkEvent, PEER_EVENTS_TOPIC, TopologyTracker};
use peer::{PeerIdentity, PeerMode};
use relay::{CircuitManager, NatManager};

pub struct DhtNode {
    swarm: Swarm<DhtBehaviour>,
    local_peer_id: PeerId,
    mode: PeerMode,
    topology: TopologyTracker,
    bootstrap_manager: BootstrapManager,
    discovery_manager: DiscoveryManager,
    failure_tracker: FailureTracker,
    circuit_manager: CircuitManager,
    nat_manager: NatManager,
    config: NetworkConfig,
    bootstrap_peer_id: Option<PeerId>,
    self_lookup_query_id: Option<kad::QueryId>,
}

impl DhtNode {
    pub async fn new(config: NetworkConfig) -> Result<Self, DhtError> {
        let identity = PeerIdentity::load_or_generate(&config.identity_path).await?;
        let local_peer_id = identity.peer_id();
        let keypair = identity.keypair().clone();

        tracing::info!(%local_peer_id, "loaded peer identity");

        let mut swarm = SwarmBuilder::with_existing_identity(keypair)
            .with_tokio()
            .with_quic()
            .with_relay_client(libp2p::noise::Config::new, libp2p::yamux::Config::default)?
            .with_behaviour(|keypair, relay_client| {
                Ok(DhtBehaviour::new(
                    keypair.public().to_peer_id(),
                    keypair,
                    relay_client,
                ))
            })?
            .with_swarm_config(|cfg| {
                cfg.with_idle_connection_timeout(std::time::Duration::from_secs(60))
            })
            .build();

        swarm
            .behaviour_mut()
            .kademlia
            .set_mode(Some(config.mode.to_kad_mode()));

        swarm.listen_on(config.listen_address.clone())?;

        Ok(Self {
            swarm,
            local_peer_id,
            mode: config.mode,
            topology: TopologyTracker::new(),
            bootstrap_manager: BootstrapManager::new(TARGET_CONNECTIONS),
            discovery_manager: DiscoveryManager::new(),
            failure_tracker: FailureTracker::new(FailureConfig::default()),
            circuit_manager: CircuitManager::new(),
            nat_manager: NatManager::new(),
            config,
            bootstrap_peer_id: None,
            self_lookup_query_id: None,
        })
    }

    pub async fn run(mut self) -> Result<(), DhtError> {
        // If we have a bootstrap address, connect to it as our first peer
        if let Some(bootstrap_addr) = &self.config.bootstrap_address {
            self.bootstrap_manager
                .start_connecting(bootstrap_addr.clone());

            if let Err(e) = self.swarm.dial(bootstrap_addr.clone()) {
                self.bootstrap_manager.fail(format!("dial failed: {e}"));
                return Err(DhtError::Connection(error::ConnectionError::DialFailed(
                    e.to_string(),
                )));
            }
        }

        if let Err(e) = self.swarm.behaviour_mut().subscribe_to_peer_events() {
            tracing::warn!("failed to subscribe to peer events: {e}");
        }

        let mut shutdown = std::pin::pin!(shutdown::shutdown_signal());

        loop {
            tokio::select! {
                event = self.swarm.select_next_some() => {
                    self.handle_swarm_event(event).await;
                }
                _ = &mut shutdown => {
                    tracing::info!("shutdown signal received");
                    break;
                }
            }
        }

        logging::log_peer_stopped(&self.local_peer_id);
        Ok(())
    }

    async fn handle_swarm_event(&mut self, event: SwarmEvent<DhtBehaviourEvent>) {
        let network_event: NetworkEvent = event.into();

        match network_event {
            NetworkEvent::NewListenAddr { address } => {
                logging::log_peer_started(&self.local_peer_id, &address);
            }
            NetworkEvent::ConnectionEstablished {
                peer_id,
                endpoint,
                num_established,
            } => {
                self.handle_connection_established(peer_id, &endpoint, num_established);
            }
            NetworkEvent::ConnectionClosed {
                peer_id,
                num_established,
                cause,
            } => {
                self.handle_connection_closed(peer_id, num_established, cause);
            }
            NetworkEvent::OutgoingConnectionError {
                peer_id: Some(peer_id),
                error,
            } => {
                self.handle_connection_error(peer_id, &error);
            }
            NetworkEvent::Behaviour(behaviour_event) => {
                self.handle_behaviour_event(*behaviour_event).await;
            }
            _ => {}
        }
    }

    fn handle_connection_established(
        &mut self,
        peer_id: PeerId,
        endpoint: &libp2p::core::ConnectedPoint,
        num_established: u32,
    ) {
        let (role, endpoint_str) = match endpoint {
            libp2p::core::ConnectedPoint::Dialer { address, .. } => {
                (logging::ConnectionRole::Dialer, format!("dialer:{address}"))
            }
            libp2p::core::ConnectedPoint::Listener { send_back_addr, .. } => (
                logging::ConnectionRole::Listener,
                format!("listener:{send_back_addr}"),
            ),
        };

        logging::log_connection_established(
            &self.local_peer_id,
            &peer_id,
            role,
            &endpoint_str,
            num_established,
        );

        self.topology.add_connection(peer_id);
        self.failure_tracker.record_success(&peer_id);

        // Log full list of connected peers for topology reconstruction
        let connected: Vec<PeerId> = self.topology.connected_peers().copied().collect();
        logging::log_connected_peers(&self.local_peer_id, &connected);

        if self.mode.maintains_full_routing_table() {
            self.swarm
                .behaviour_mut()
                .kademlia
                .add_address(&peer_id, endpoint.get_remote_address().clone());

            logging::log_routing_table_updated(
                &peer_id,
                dht::RoutingAction::Added,
                self.topology.connected_count(),
            );
        }

        match self.bootstrap_manager.state() {
            BootstrapState::ConnectingToBootstrap { .. } => {
                self.bootstrap_manager.bootstrap_connected(peer_id);
                self.bootstrap_peer_id = Some(peer_id);

                let query_id = self
                    .swarm
                    .behaviour_mut()
                    .kademlia
                    .get_closest_peers(self.local_peer_id);

                self.self_lookup_query_id = Some(query_id);
                self.bootstrap_manager.start_self_lookup();
            }
            BootstrapState::ConnectingToClosest { .. } => {
                if self.bootstrap_manager.peer_connected() {
                    self.finalize_bootstrap();
                }
            }
            _ => {}
        }
    }

    fn handle_connection_closed(
        &mut self,
        peer_id: PeerId,
        num_established: u32,
        cause: Option<String>,
    ) {
        logging::log_connection_closed(
            &self.local_peer_id,
            &peer_id,
            num_established,
            cause.as_deref(),
        );

        if num_established == 0 {
            self.topology.remove_connection(&peer_id);

            // Log full list of connected peers for topology reconstruction
            let connected: Vec<PeerId> = self.topology.connected_peers().copied().collect();
            logging::log_connected_peers(&self.local_peer_id, &connected);

            if self.mode.maintains_full_routing_table() {
                self.swarm.behaviour_mut().kademlia.remove_peer(&peer_id);

                logging::log_routing_table_updated(
                    &peer_id,
                    dht::RoutingAction::Removed,
                    self.topology.connected_count(),
                );
            }
        }
    }

    fn handle_connection_error(&mut self, peer_id: PeerId, error: &str) {
        tracing::warn!(%peer_id, %error, "connection error");

        let status = self.failure_tracker.record_failure(peer_id);

        match status {
            FailureStatus::Evict => {
                self.evict_peer(peer_id);
            }
            FailureStatus::Suspend => {
                tracing::info!(%peer_id, "peer suspended from routing");
            }
            FailureStatus::Continue => {}
        }
    }

    fn evict_peer(&mut self, peer_id: PeerId) {
        tracing::warn!(%peer_id, "evicting peer from routing table");

        self.swarm.behaviour_mut().kademlia.remove_peer(&peer_id);
        self.failure_tracker.clear(&peer_id);

        logging::log_routing_table_updated(
            &peer_id,
            dht::RoutingAction::Evicted,
            self.topology.connected_count(),
        );

        let event = PeerEvent::unreachable(
            peer_id,
            self.local_peer_id,
            self.failure_tracker.failure_count(&peer_id),
        );

        if let Ok(data) = event.to_bytes() {
            let topic = gossipsub::IdentTopic::new(PEER_EVENTS_TOPIC);
            if let Err(e) = self.swarm.behaviour_mut().gossipsub.publish(topic, data) {
                tracing::warn!("failed to publish unreachable event: {e}");
            } else {
                logging::log_peer_unreachable_broadcast(&self.local_peer_id, &peer_id);
            }
        }
    }

    async fn handle_behaviour_event(&mut self, event: network::BehaviourEvent) {
        match event {
            network::BehaviourEvent::Kademlia(kad_event) => {
                self.handle_kademlia_event(kad_event);
            }
            network::BehaviourEvent::Gossipsub(gossip_event) => {
                self.handle_gossipsub_event(gossip_event);
            }
            network::BehaviourEvent::RelayClient(relay_event) => {
                self.handle_relay_client_event(relay_event);
            }
            network::BehaviourEvent::Dcutr(dcutr_event) => {
                self.handle_dcutr_event(dcutr_event);
            }
            network::BehaviourEvent::Autonat(autonat_event) => {
                self.handle_autonat_event(autonat_event);
            }
            network::BehaviourEvent::Identify(identify_event) => {
                self.handle_identify_event(*identify_event);
            }
            network::BehaviourEvent::RelayServer(_) => {}
        }
    }

    fn handle_kademlia_event(&mut self, event: kad::Event) {
        match event {
            kad::Event::OutboundQueryProgressed {
                id,
                result: kad::QueryResult::GetClosestPeers(result),
                ..
            } => {
                if Some(id) == self.self_lookup_query_id {
                    match result {
                        Ok(kad::GetClosestPeersOk { peers, .. }) => {
                            let peer_ids: Vec<PeerId> =
                                peers.into_iter().map(|info| info.peer_id).collect();
                            self.bootstrap_manager.self_lookup_completed(peer_ids.len());

                            for peer_id in peer_ids.into_iter().take(TARGET_CONNECTIONS) {
                                if peer_id != self.local_peer_id
                                    && !self.topology.is_connected(&peer_id)
                                    && let Some(addrs) = self.topology.get_peer_addresses(&peer_id)
                                {
                                    for addr in addrs.clone() {
                                        let _ = self.swarm.dial(addr);
                                    }
                                }
                            }
                        }
                        Err(e) => {
                            self.bootstrap_manager
                                .fail(format!("self lookup failed: {e:?}"));
                        }
                    }
                }

                self.discovery_manager.query_completed(&id);
            }
            kad::Event::RoutingUpdated {
                peer, addresses, ..
            } => {
                for addr in addresses.iter() {
                    self.topology.add_peer_address(peer, addr.clone());
                }
            }
            _ => {}
        }
    }

    fn handle_gossipsub_event(&mut self, event: gossipsub::Event) {
        if let gossipsub::Event::Message {
            propagation_source,
            message,
            ..
        } = event
            && message.topic.as_str() == PEER_EVENTS_TOPIC
        {
            logging::log_gossip_message_received(
                &self.local_peer_id,
                &propagation_source,
                PEER_EVENTS_TOPIC,
            );

            if let Ok(peer_event) = PeerEvent::from_bytes(&message.data) {
                let unreachable_peer_id = peer_event.peer_id();
                if unreachable_peer_id != self.local_peer_id {
                    tracing::info!(
                        %unreachable_peer_id,
                        "received unreachable notification"
                    );

                    self.swarm
                        .behaviour_mut()
                        .kademlia
                        .remove_peer(&unreachable_peer_id);

                    self.failure_tracker.clear(&unreachable_peer_id);
                }
            }
        }
    }

    fn handle_relay_client_event(&mut self, event: libp2p_relay::client::Event) {
        match event {
            libp2p_relay::client::Event::ReservationReqAccepted { relay_peer_id, .. } => {
                self.circuit_manager.reservation_accepted(relay_peer_id);
                self.topology.add_relay(relay_peer_id);
                logging::log_relay_reservation_accepted(&self.local_peer_id, &relay_peer_id);
            }
            libp2p_relay::client::Event::OutboundCircuitEstablished { relay_peer_id, .. } => {
                tracing::debug!(%relay_peer_id, "outbound circuit established");
            }
            libp2p_relay::client::Event::InboundCircuitEstablished { src_peer_id, .. } => {
                tracing::debug!(%src_peer_id, "inbound circuit established");
            }
        }
    }

    fn handle_dcutr_event(&mut self, event: libp2p::dcutr::Event) {
        let remote_peer_id = event.remote_peer_id;
        match event.result {
            Ok(_connection_id) => {
                self.nat_manager.hole_punch_succeeded(remote_peer_id);
                logging::log_hole_punch_result(&self.local_peer_id, &remote_peer_id, true);
                self.circuit_manager.release_reservation();
            }
            Err(error) => {
                self.nat_manager
                    .hole_punch_failed(remote_peer_id, format!("{error:?}"));
                logging::log_hole_punch_result(&self.local_peer_id, &remote_peer_id, false);
            }
        }
    }

    fn handle_autonat_event(&mut self, event: autonat::Event) {
        if let autonat::Event::StatusChanged { new, .. } = event {
            match new {
                autonat::NatStatus::Public(addr) => {
                    self.nat_manager.set_public(addr.clone());
                    logging::log_nat_status_detected(
                        &self.local_peer_id,
                        &relay::NatStatus::Public {
                            observed_addr: addr,
                        },
                    );
                }
                autonat::NatStatus::Private => {
                    self.nat_manager.set_private();
                    logging::log_nat_status_detected(
                        &self.local_peer_id,
                        &relay::NatStatus::Private,
                    );

                    if let Some(relay_peer_id) = self.bootstrap_peer_id {
                        self.request_relay_reservation(relay_peer_id);
                    }
                }
                autonat::NatStatus::Unknown => {}
            }
        }
    }

    fn handle_identify_event(&mut self, event: identify::Event) {
        if let identify::Event::Received { peer_id, info, .. } = event {
            for addr in info.listen_addrs {
                self.swarm
                    .behaviour_mut()
                    .kademlia
                    .add_address(&peer_id, addr.clone());
                self.topology.add_peer_address(peer_id, addr);
            }
        }
    }

    fn request_relay_reservation(&mut self, relay_peer_id: PeerId) {
        if self.circuit_manager.has_active_reservation() {
            return;
        }

        self.circuit_manager.start_reservation(relay_peer_id);
        logging::log_relay_reservation_requested(&self.local_peer_id, &relay_peer_id);

        if let Some(addrs) = self.topology.get_peer_addresses(&relay_peer_id) {
            for addr in addrs.clone() {
                let relay_addr = addr.with(libp2p::multiaddr::Protocol::P2pCircuit);

                if let Err(e) = self.swarm.listen_on(relay_addr) {
                    tracing::warn!("failed to listen on relay: {e}");
                }
            }
        }
    }

    fn finalize_bootstrap(&mut self) {
        if let Some(bootstrap_peer_id) = self.bootstrap_peer_id {
            let connected: HashSet<_> = self.topology.connected_peers().copied().collect();
            let should_keep_bootstrap =
                connected.len() <= TARGET_CONNECTIONS || connected.contains(&bootstrap_peer_id);

            if !should_keep_bootstrap {
                tracing::info!(
                    %bootstrap_peer_id,
                    "evicting bootstrap peer (not among k-closest)"
                );
                let _ = self.swarm.disconnect_peer_id(bootstrap_peer_id);
            }
        }

        self.bootstrap_manager.complete();

        logging::log_topology_snapshot(
            &self.local_peer_id,
            self.topology.connected_count(),
            self.topology.connected_count(),
            self.topology.known_relays().count(),
        );
    }
}
