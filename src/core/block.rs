//! Block structure for SLIM-CHAIN

use serde::{Deserialize, Serialize};

use super::types::{Hash, PublicKey, Signature, BlockHeight, Timestamp, hash_bytes};
use super::transaction::Transaction;

/// A block in the SLIM-CHAIN
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Block {
    /// Block header
    pub header: BlockHeader,

    /// Transactions in this block
    pub transactions: Vec<Transaction>,

    /// Validator signature over block header hash
    pub signature: Signature,
}

/// Block header
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlockHeader {
    /// Block height
    pub height: BlockHeight,

    /// Hash of previous block
    pub prev_hash: Hash,

    /// Merkle root of transactions
    pub tx_root: Hash,

    /// Block timestamp
    pub timestamp: Timestamp,

    /// Validator who produced this block
    pub validator: PublicKey,

    /// Chain ID
    pub chain_id: String,
}

impl Block {
    /// Create a new block
    pub fn new(
        height: BlockHeight,
        prev_hash: Hash,
        transactions: Vec<Transaction>,
        validator: PublicKey,
        chain_id: String,
    ) -> Self {
        let timestamp = chrono::Utc::now().timestamp_millis() as u64;
        let tx_root = Self::compute_tx_root(&transactions);

        let header = BlockHeader {
            height,
            prev_hash,
            tx_root,
            timestamp,
            validator,
            chain_id,
        };

        Self {
            header,
            transactions,
            signature: vec![0u8; 64], // Placeholder, will be set by validator
        }
    }

    /// Create genesis block
    pub fn genesis(chain_id: &str) -> Self {
        Self {
            header: BlockHeader {
                height: 0,
                prev_hash: [0u8; 32],
                tx_root: [0u8; 32],
                timestamp: 0,
                validator: [0u8; 32],
                chain_id: chain_id.to_string(),
            },
            transactions: vec![],
            signature: vec![0u8; 64],
        }
    }

    /// Compute block hash
    pub fn hash(&self) -> Hash {
        self.header.hash()
    }

    /// Compute merkle root of transactions
    fn compute_tx_root(transactions: &[Transaction]) -> Hash {
        if transactions.is_empty() {
            return [0u8; 32];
        }

        // Simple merkle root: hash all tx hashes together
        let mut data = Vec::new();
        for tx in transactions {
            data.extend_from_slice(&tx.tx_hash);
        }
        hash_bytes(&data)
    }

    /// Set block signature
    pub fn set_signature(&mut self, signature: Signature) {
        self.signature = signature;
    }

    /// Verify block integrity
    pub fn verify(&self) -> bool {
        // Verify transaction root
        let computed_root = Self::compute_tx_root(&self.transactions);
        if computed_root != self.header.tx_root {
            return false;
        }

        // Verify all transaction signatures
        for tx in &self.transactions {
            if !tx.verify_signature() {
                return false;
            }
        }

        true
    }

    /// Serialize to bytes
    pub fn to_bytes(&self) -> Vec<u8> {
        bincode::serialize(self).unwrap_or_default()
    }

    /// Deserialize from bytes
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        bincode::deserialize(bytes).ok()
    }
}

impl BlockHeader {
    /// Compute header hash
    pub fn hash(&self) -> Hash {
        let data = bincode::serialize(self).unwrap_or_default();
        hash_bytes(&data)
    }
}

/// Compact block representation for RPC
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlockInfo {
    pub height: BlockHeight,
    pub hash: String,
    pub prev_hash: String,
    pub tx_root: String,
    pub timestamp: Timestamp,
    pub validator: String,
    pub tx_count: usize,
}

impl From<&Block> for BlockInfo {
    fn from(block: &Block) -> Self {
        Self {
            height: block.header.height,
            hash: hex::encode(block.hash()),
            prev_hash: hex::encode(block.header.prev_hash),
            tx_root: hex::encode(block.header.tx_root),
            timestamp: block.header.timestamp,
            validator: hex::encode(block.header.validator),
            tx_count: block.transactions.len(),
        }
    }
}
