//! Transaction types for SLIM-CHAIN
//!
//! Transactions in SLIM-CHAIN are hash records from FRUX-AUDIT.
//! Each transaction contains:
//! - The data hash (SHA-256)
//! - The signature (Ed25519)
//! - The signer's public key
//! - Optional metadata

use serde::{Deserialize, Serialize};
use ed25519_dalek::{Verifier, VerifyingKey, Signature as Ed25519Signature};

use super::types::{Hash, PublicKey, Signature, Timestamp, AuditMetadata, hash_bytes};

/// A transaction (hash record) on SLIM-CHAIN
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transaction {
    /// Unique transaction hash (computed from content)
    pub tx_hash: Hash,

    /// The data hash being recorded (from FRUX-AUDIT)
    pub data_hash: Hash,

    /// Ed25519 signature of the data hash
    pub signature: Signature,

    /// Signer's public key
    pub public_key: PublicKey,

    /// Timestamp when submitted
    pub timestamp: Timestamp,

    /// Optional audit metadata
    #[serde(default)]
    pub metadata: AuditMetadata,
}

impl Transaction {
    /// Create a new transaction
    pub fn new(
        data_hash: Hash,
        signature: Signature,
        public_key: PublicKey,
        metadata: AuditMetadata,
    ) -> Self {
        let timestamp = chrono::Utc::now().timestamp_millis() as u64;

        // Compute transaction hash from content
        let tx_hash = Self::compute_tx_hash(&data_hash, &signature, &public_key, timestamp);

        Self {
            tx_hash,
            data_hash,
            signature,
            public_key,
            timestamp,
            metadata,
        }
    }

    /// Compute transaction hash
    fn compute_tx_hash(
        data_hash: &Hash,
        signature: &Signature,
        public_key: &PublicKey,
        timestamp: Timestamp,
    ) -> Hash {
        let mut data = Vec::new();
        data.extend_from_slice(data_hash);
        data.extend_from_slice(signature);
        data.extend_from_slice(public_key);
        data.extend_from_slice(&timestamp.to_le_bytes());
        hash_bytes(&data)
    }

    /// Verify the transaction signature
    pub fn verify_signature(&self) -> bool {
        // Parse public key
        let verifying_key = match VerifyingKey::from_bytes(&self.public_key) {
            Ok(key) => key,
            Err(_) => return false,
        };

        // Parse signature - ed25519-dalek 2.x uses try_from or TryInto
        let sig_bytes: [u8; 64] = match self.signature.as_slice().try_into() {
            Ok(b) => b,
            Err(_) => return false,
        };
        let signature = Ed25519Signature::from_bytes(&sig_bytes);

        // Verify signature over data hash
        verifying_key.verify(&self.data_hash, &signature).is_ok()
    }

    /// Serialize to bytes for storage
    pub fn to_bytes(&self) -> Vec<u8> {
        bincode::serialize(self).unwrap_or_default()
    }

    /// Deserialize from bytes
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        bincode::deserialize(bytes).ok()
    }
}

/// Transaction submission request (from RPC)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TxSubmitRequest {
    pub hash: String,           // Data hash (hex)
    pub signature: String,      // Signature (base64)
    pub public_key: String,     // Public key (hex)
    #[serde(default)]
    pub metadata: AuditMetadata,
}

impl TxSubmitRequest {
    /// Convert to Transaction
    pub fn to_transaction(&self) -> Result<Transaction, String> {
        // Parse data hash
        let data_hash: Hash = hex::decode(&self.hash)
            .map_err(|e| format!("Invalid hash: {}", e))?
            .try_into()
            .map_err(|_| "Hash must be 32 bytes")?;

        // Parse signature (base64)
        let sig_bytes = base64::decode(&self.signature)
            .map_err(|e| format!("Invalid signature: {}", e))?;
        let signature: Signature = sig_bytes
            .try_into()
            .map_err(|_| "Signature must be 64 bytes")?;

        // Parse public key
        let pk_bytes = hex::decode(&self.public_key)
            .map_err(|e| format!("Invalid public key: {}", e))?;
        let public_key: PublicKey = pk_bytes
            .try_into()
            .map_err(|_| "Public key must be 32 bytes")?;

        Ok(Transaction::new(data_hash, signature, public_key, self.metadata.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{SigningKey, Signer};
    use rand::rngs::OsRng;

    #[test]
    fn test_transaction_signature() {
        // Generate key pair
        let signing_key = SigningKey::generate(&mut OsRng);
        let verifying_key = signing_key.verifying_key();

        // Create data hash
        let data_hash = hash_bytes(b"test data");

        // Sign
        let signature = signing_key.sign(&data_hash);

        // Create transaction
        let tx = Transaction::new(
            data_hash,
            signature.to_bytes(),
            verifying_key.to_bytes(),
            AuditMetadata::default(),
        );

        // Verify
        assert!(tx.verify_signature());
    }
}
