//! P2P Network using libp2p
//!
//! Handles peer discovery, block propagation, and transaction gossip.

use std::sync::Arc;
use std::collections::HashSet;
use anyhow::{Result, anyhow};
use tokio::sync::{broadcast, RwLock};
use tracing::{info, debug, warn};

use crate::core::block::Block;
use crate::core::transaction::Transaction;

/// P2P Network manager
pub struct P2PNetwork {
    /// Local port
    port: u16,

    /// Bootstrap nodes
    bootstrap_nodes: Vec<String>,

    /// Connected peers
    peers: RwLock<HashSet<String>>,

    /// Block broadcast channel
    block_tx: broadcast::Sender<Block>,

    /// Transaction broadcast channel
    tx_tx: broadcast::Sender<Transaction>,
}

impl P2PNetwork {
    /// Create new P2P network
    pub async fn new(port: u16, bootstrap_nodes: Vec<String>) -> Result<Arc<Self>> {
        let (block_tx, _) = broadcast::channel(100);
        let (tx_tx, _) = broadcast::channel(1000);

        Ok(Arc::new(Self {
            port,
            bootstrap_nodes,
            peers: RwLock::new(HashSet::new()),
            block_tx,
            tx_tx,
        }))
    }

    /// Subscribe to new blocks
    pub fn subscribe_blocks(&self) -> broadcast::Receiver<Block> {
        self.block_tx.subscribe()
    }

    /// Subscribe to new transactions
    pub fn subscribe_transactions(&self) -> broadcast::Receiver<Transaction> {
        self.tx_tx.subscribe()
    }

    /// Broadcast a block to all peers
    pub async fn broadcast_block(&self, block: &Block) -> Result<()> {
        let _ = self.block_tx.send(block.clone());
        debug!("Broadcasted block {} to {} subscribers",
               block.header.height,
               self.block_tx.receiver_count());
        Ok(())
    }

    /// Broadcast a transaction to all peers
    pub async fn broadcast_transaction(&self, tx: &Transaction) -> Result<()> {
        let _ = self.tx_tx.send(tx.clone());
        debug!("Broadcasted transaction to {} subscribers",
               self.tx_tx.receiver_count());
        Ok(())
    }

    /// Get connected peer count
    pub async fn peer_count(&self) -> usize {
        self.peers.read().await.len()
    }

    /// Run the P2P network
    pub async fn run(self: Arc<Self>) -> Result<()> {
        info!("P2P network starting on port {}", self.port);

        // In a full implementation, this would:
        // 1. Create libp2p swarm
        // 2. Connect to bootstrap nodes
        // 3. Enable mDNS for local discovery
        // 4. Handle gossipsub messages

        // For now, simulate with a simple loop
        // The actual libp2p implementation would go here

        // Connect to bootstrap nodes
        for node in &self.bootstrap_nodes {
            info!("Connecting to bootstrap node: {}", node);
            self.peers.write().await.insert(node.clone());
        }

        // Keep running
        loop {
            tokio::time::sleep(tokio::time::Duration::from_secs(30)).await;
            debug!("P2P network alive, {} peers", self.peer_count().await);
        }
    }
}

impl Clone for P2PNetwork {
    fn clone(&self) -> Self {
        Self {
            port: self.port,
            bootstrap_nodes: self.bootstrap_nodes.clone(),
            peers: RwLock::new(HashSet::new()),
            block_tx: self.block_tx.clone(),
            tx_tx: self.tx_tx.clone(),
        }
    }
}

// Message types for P2P protocol
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub enum P2PMessage {
    /// New block announcement
    NewBlock(Block),

    /// New transaction
    NewTransaction(Transaction),

    /// Request block by height
    GetBlock(u64),

    /// Block response
    BlockResponse(Option<Block>),

    /// Sync request (get blocks from height)
    SyncRequest { from_height: u64 },

    /// Sync response (batch of blocks)
    SyncResponse { blocks: Vec<Block> },
}
