use std::io;

use libp2p::kad::NoKnownPeers;

#[derive(Debug, thiserror::Error)]
pub enum DhtError {
    #[error(transparent)]
    Identity(#[from] IdentityError),
    #[error(transparent)]
    Routing(#[from] RoutingError),
    #[error(transparent)]
    Connection(#[from] ConnectionError),
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Noise(#[from] libp2p::noise::Error),
    #[error(transparent)]
    BehaviourBuilder(#[from] libp2p::BehaviourBuilderError),
    #[error(transparent)]
    TransportListen(#[from] libp2p::TransportError<io::Error>),
}

#[derive(Debug, thiserror::Error)]
pub enum IdentityError {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    PemParse(#[from] pem::PemError),
    #[error("invalid key length: expected 32 bytes, got {0}")]
    InvalidKeyLength(usize),
    #[error(transparent)]
    Decoding(#[from] libp2p::identity::DecodingError),
}

#[derive(Debug, thiserror::Error)]
pub enum RoutingError {
    #[error("query failed: {0}")]
    QueryFailed(String),
    #[error(transparent)]
    NoKnownPeers(#[from] NoKnownPeers),
}

#[derive(Debug, thiserror::Error)]
pub enum ConnectionError {
    #[error("dial failed: {0}")]
    DialFailed(String),
}
