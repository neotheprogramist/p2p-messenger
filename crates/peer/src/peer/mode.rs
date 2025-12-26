use libp2p::kad;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PeerMode {
    #[default]
    Server,
    Client,
}

impl PeerMode {
    pub fn to_kad_mode(self) -> kad::Mode {
        match self {
            Self::Server => kad::Mode::Server,
            Self::Client => kad::Mode::Client,
        }
    }

    pub fn maintains_full_routing_table(self) -> bool {
        matches!(self, Self::Server)
    }
}

impl std::str::FromStr for PeerMode {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "server" => Ok(Self::Server),
            "client" => Ok(Self::Client),
            _ => Err(format!("invalid mode: {s}, expected 'server' or 'client'")),
        }
    }
}

impl std::fmt::Display for PeerMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Server => write!(f, "server"),
            Self::Client => write!(f, "client"),
        }
    }
}
