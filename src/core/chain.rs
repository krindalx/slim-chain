//! Chain state management

use std::sync::Arc;
use tokio::sync::RwLock;
use anyhow::{Result, anyhow};

use super::types::{Hash, BlockHeight, hash_to_hex, hex_to_hash};
use super::block::{Block, BlockInfo};
use super::transaction::Transaction;
use crate::storage::Storage;

/// The blockchain state
pub struct Chain {
    /// Storage backend
    storage: Arc<dyn Storage>,

    /// Chain ID
    chain_id: String,

    /// Current block height
    height: RwLock<BlockHeight>,

    /// Latest block hash
    latest_hash: RwLock<Hash>,

    /// Pending transactions (mempool)
    mempool: RwLock<Vec<Transaction>>,
}

impl Chain {
    /// Create a new chain
    pub fn new<S: Storage + 'static>(storage: S, chain_id: String) -> Result<Arc<Self>> {
        let storage = Arc::new(storage) as Arc<dyn Storage>;

        // Load or create genesis
        let (height, latest_hash) = match storage.get_latest_block()? {
            Some(block) => (block.header.height, block.hash()),
            None => {
                // Create genesis block
                let genesis = Block::genesis(&chain_id);
                storage.put_block(&genesis)?;
                (0, genesis.hash())
            }
        };

        Ok(Arc::new(Self {
            storage,
            chain_id,
            height: RwLock::new(height),
            latest_hash: RwLock::new(latest_hash),
            mempool: RwLock::new(Vec::new()),
        }))
    }

    /// Get chain ID
    pub fn chain_id(&self) -> &str {
        &self.chain_id
    }

    /// Get current height
    pub async fn height(&self) -> BlockHeight {
        *self.height.read().await
    }

    /// Get latest block hash
    pub async fn latest_hash(&self) -> Hash {
        *self.latest_hash.read().await
    }

    /// Get chain info
    pub async fn info(&self) -> ChainInfo {
        ChainInfo {
            chain_id: self.chain_id.clone(),
            height: *self.height.read().await,
            latest_hash: hash_to_hex(&*self.latest_hash.read().await),
        }
    }

    /// Add transaction to mempool
    pub async fn add_transaction(&self, tx: Transaction) -> Result<Hash> {
        // Verify signature
        if !tx.verify_signature() {
            return Err(anyhow!("Invalid transaction signature"));
        }

        // Check for duplicates
        if self.storage.get_transaction(&tx.tx_hash)?.is_some() {
            return Err(anyhow!("Transaction already exists"));
        }

        let tx_hash = tx.tx_hash;
        self.mempool.write().await.push(tx);

        Ok(tx_hash)
    }

    /// Get pending transactions
    pub async fn get_pending_transactions(&self, limit: usize) -> Vec<Transaction> {
        let mempool = self.mempool.read().await;
        mempool.iter().take(limit).cloned().collect()
    }

    /// Clear transactions from mempool
    pub async fn clear_transactions(&self, tx_hashes: &[Hash]) {
        let mut mempool = self.mempool.write().await;
        mempool.retain(|tx| !tx_hashes.contains(&tx.tx_hash));
    }

    /// Add a new block
    pub async fn add_block(&self, block: Block) -> Result<()> {
        // Verify block
        if !block.verify() {
            return Err(anyhow!("Invalid block"));
        }

        // Verify parent
        let latest = self.latest_hash.read().await;
        if block.header.prev_hash != *latest {
            return Err(anyhow!("Block doesn't connect to chain"));
        }

        // Verify height
        let height = self.height.read().await;
        if block.header.height != *height + 1 {
            return Err(anyhow!("Invalid block height"));
        }

        drop(latest);
        drop(height);

        // Store block
        self.storage.put_block(&block)?;

        // Store transactions
        for tx in &block.transactions {
            self.storage.put_transaction(tx)?;
        }

        // Update state
        let block_hash = block.hash();
        *self.height.write().await = block.header.height;
        *self.latest_hash.write().await = block_hash;

        // Clear confirmed transactions from mempool
        let tx_hashes: Vec<Hash> = block.transactions.iter().map(|tx| tx.tx_hash).collect();
        self.clear_transactions(&tx_hashes).await;

        Ok(())
    }

    /// Get block by height
    pub fn get_block_by_height(&self, height: BlockHeight) -> Result<Option<Block>> {
        self.storage.get_block_by_height(height)
    }

    /// Get block by hash
    pub fn get_block_by_hash(&self, hash: &Hash) -> Result<Option<Block>> {
        self.storage.get_block_by_hash(hash)
    }

    /// Get transaction by hash
    pub fn get_transaction(&self, tx_hash: &Hash) -> Result<Option<Transaction>> {
        self.storage.get_transaction(tx_hash)
    }

    /// Get block height for a transaction
    pub fn get_tx_block_height(&self, tx_hash: &Hash) -> Result<Option<BlockHeight>> {
        self.storage.get_tx_block_height(tx_hash)
    }

    /// Verify a data hash exists on chain
    pub fn verify_hash(&self, data_hash: &Hash) -> Result<Option<VerifyResult>> {
        // Look up by data hash
        if let Some(tx) = self.storage.get_transaction_by_data_hash(data_hash)? {
            // Find which block contains this transaction
            let block_height = self.storage.get_tx_block_height(&tx.tx_hash)?;

            Ok(Some(VerifyResult {
                found: true,
                tx_hash: hash_to_hex(&tx.tx_hash),
                block_height,
                timestamp: tx.timestamp,
                signature: base64::encode(&tx.signature),
                public_key: hex::encode(&tx.public_key),
            }))
        } else {
            Ok(None)
        }
    }
}

impl Clone for Chain {
    fn clone(&self) -> Self {
        // This is a shallow clone - storage is shared
        Self {
            storage: self.storage.clone(),
            chain_id: self.chain_id.clone(),
            height: RwLock::new(0), // Will be synced
            latest_hash: RwLock::new([0u8; 32]),
            mempool: RwLock::new(Vec::new()),
        }
    }
}

/// Chain information
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ChainInfo {
    pub chain_id: String,
    pub height: BlockHeight,
    pub latest_hash: String,
}

/// Hash verification result
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct VerifyResult {
    pub found: bool,
    pub tx_hash: String,
    pub block_height: Option<BlockHeight>,
    pub timestamp: u64,
    pub signature: String,
    pub public_key: String,
}
