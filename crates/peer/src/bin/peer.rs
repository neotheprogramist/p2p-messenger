use std::path::PathBuf;

use clap::Parser;
use libp2p::Multiaddr;
use peer::{DhtNode, config::NetworkConfig, error::DhtError, peer::PeerMode};

#[derive(Parser, Debug)]
#[command(name = "peer")]
#[command(about = "P2P network peer node")]
struct Args {
    /// Path to identity PEM file
    #[arg(long, env, default_value = "./data/identity.pem")]
    identity: PathBuf,

    /// Listen address (multiaddr format)
    #[arg(long, env, default_value = "/ip4/0.0.0.0/udp/0/quic-v1")]
    listen: Multiaddr,

    /// Bootstrap node address. If not provided, this node acts as a bootstrap node.
    #[arg(long, env)]
    bootstrap: Option<Multiaddr>,

    /// Peer mode (server or client)
    #[arg(long, env, default_value = "server")]
    mode: PeerMode,
}

#[tokio::main]
async fn main() -> Result<(), DhtError> {
    shared::logging::init();

    let args = Args::parse();

    let config = NetworkConfig {
        listen_address: args.listen,
        bootstrap_address: args.bootstrap,
        mode: args.mode,
        identity_path: args.identity,
    };

    let node = DhtNode::new(config).await?;
    node.run().await
}
