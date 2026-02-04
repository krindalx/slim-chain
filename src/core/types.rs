//! Core types for SLIM-CHAIN

use serde::{Deserialize, Serialize};
use sha2::{Sha256, Digest};

/// 32-byte hash (SHA-256)
pub type Hash = [u8; 32];

/// Ed25519 public key
pub type PublicKey = [u8; 32];

/// Ed25519 signature (using Vec for serde compatibility)
pub type Signature = Vec<u8>;

/// Block height
pub type BlockHeight = u64;

/// Timestamp in milliseconds
pub type Timestamp = u64;

/// Compute SHA-256 hash
pub fn hash_bytes(data: &[u8]) -> Hash {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hasher.finalize().into()
}

/// Convert hash to hex string
pub fn hash_to_hex(hash: &Hash) -> String {
    hex::encode(hash)
}

/// Convert hex string to hash
pub fn hex_to_hash(s: &str) -> Result<Hash, hex::FromHexError> {
    let bytes = hex::decode(s)?;
    if bytes.len() != 32 {
        return Err(hex::FromHexError::InvalidStringLength);
    }
    let mut hash = [0u8; 32];
    hash.copy_from_slice(&bytes);
    Ok(hash)
}

/// Transaction status
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TxStatus {
    Pending,
    Confirmed,
    Failed,
}

/// Metadata for audit records
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditMetadata {
    pub tenant_id: Option<String>,
    pub source: Option<String>,
    pub ai_provider: Option<String>,
    pub model: Option<String>,
}

impl Default for AuditMetadata {
    fn default() -> Self {
        Self {
            tenant_id: None,
            source: None,
            ai_provider: None,
            model: None,
        }
    }
}
