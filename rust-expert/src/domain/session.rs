use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest, Sha256};

const TOKEN_BYTES: usize = 32;
const ENCODED_BYTES: usize = (TOKEN_BYTES * 8).div_ceil(6);

/// A bearer credential. Keep it out of logs and persist only its digest.
pub struct SessionToken([u8; TOKEN_BYTES]);

#[derive(Clone, Copy)]
pub struct SessionDigest([u8; TOKEN_BYTES]);

impl SessionToken {
    pub fn generate() -> Result<Self, getrandom::Error> {
        let mut bytes = [0; TOKEN_BYTES];
        getrandom::fill(&mut bytes)?;
        Ok(Self(bytes))
    }

    pub fn parse(encoded: &str) -> Option<Self> {
        if encoded.len() != ENCODED_BYTES {
            return None;
        }
        let mut bytes = [0; TOKEN_BYTES];
        URL_SAFE_NO_PAD.decode_slice(encoded, &mut bytes).ok()?;
        Some(Self(bytes))
    }

    pub fn encode(&self) -> String {
        URL_SAFE_NO_PAD.encode(self.0)
    }

    pub fn digest(&self) -> SessionDigest {
        SessionDigest(Sha256::digest(self.0).into())
    }
}

impl SessionDigest {
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}
