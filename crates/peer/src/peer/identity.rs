use std::path::Path;

use libp2p::identity::{Keypair, ed25519};
use tokio::fs;

use crate::error::IdentityError;

const PEM_TAG: &str = "ED25519 PRIVATE KEY";

#[derive(Debug)]
pub struct PeerIdentity {
    keypair: Keypair,
}

impl PeerIdentity {
    pub fn generate() -> Self {
        Self {
            keypair: Keypair::generate_ed25519(),
        }
    }

    pub fn from_pem(pem_data: &str) -> Result<Self, IdentityError> {
        let pem = pem::parse(pem_data)?;
        let secret_bytes = pem.contents();
        if secret_bytes.len() != 32 {
            return Err(IdentityError::InvalidKeyLength(secret_bytes.len()));
        }
        let mut key_bytes: [u8; 32] = [0u8; 32];
        key_bytes.copy_from_slice(secret_bytes);
        let secret = ed25519::SecretKey::try_from_bytes(key_bytes)?;
        let keypair = ed25519::Keypair::from(secret);
        Ok(Self {
            keypair: keypair.into(),
        })
    }

    #[must_use]
    pub fn secret_key_pem(&self) -> String {
        let ed25519_keypair = self
            .keypair
            .clone()
            .try_into_ed25519()
            .expect("keypair is ed25519");
        let secret = ed25519_keypair.secret();
        let secret_bytes = secret.as_ref();
        pem::encode(&pem::Pem::new(PEM_TAG, secret_bytes))
    }

    pub async fn save<P: AsRef<Path>>(&self, path: P) -> Result<(), IdentityError> {
        if let Some(parent) = path.as_ref().parent().filter(|d| !d.as_os_str().is_empty()) {
            fs::create_dir_all(parent).await?;
        }
        fs::write(path.as_ref(), self.secret_key_pem()).await?;
        Ok(())
    }

    pub async fn load<P: AsRef<Path>>(path: P) -> Result<Self, IdentityError> {
        let pem_data = fs::read_to_string(path).await?;
        Self::from_pem(&pem_data)
    }

    pub async fn load_or_generate<P: AsRef<Path>>(path: P) -> Result<Self, IdentityError> {
        if path.as_ref().exists() {
            Self::load(&path).await
        } else {
            let identity = Self::generate();
            identity.save(&path).await?;
            Ok(identity)
        }
    }

    #[must_use]
    pub fn keypair(&self) -> &Keypair {
        &self.keypair
    }

    #[must_use]
    pub fn peer_id(&self) -> libp2p::PeerId {
        self.keypair.public().to_peer_id()
    }
}
