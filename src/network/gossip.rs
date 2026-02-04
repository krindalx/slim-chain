//! HTTP-based gossip protocol for transaction and block propagation
//!
//! Each node maintains a list of peer URLs and propagates:
//! - New transactions to all peers
//! - New blocks to all peers
//! - Sync requests to catch up on missed blocks

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::RwLock;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tracing::{info, debug, warn, error};

use crate::core::block::Block;
use crate::core::transaction::Transaction;
use crate::auth::node_auth::NodeAuthManager;

/// Gossip message types
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum GossipMessage {
    /// New transaction to propagate
    NewTransaction(Transaction),
    /// New block announcement
    NewBlock(Block),
    /// Request blocks from height
    SyncRequest { from_height: u64 },
    /// Sync response with blocks
    SyncResponse { blocks: Vec<Block> },
    /// Peer discovery - share known peers
    PeerAnnounce { peers: Vec<String> },
    /// Heartbeat/ping
    Ping { node_id: String, height: u64 },
    /// Pong response
    Pong { node_id: String, height: u64 },
}

/// Peer information
#[derive(Debug, Clone)]
pub struct PeerInfo {
    /// Peer URL (e.g., "http://node1:8545")
    pub url: String,
    /// Last known block height
    pub height: u64,
    /// Last successful contact timestamp
    pub last_seen: u64,
    /// Number of failed connection attempts
    pub failures: u32,
    /// Is this peer currently reachable
    pub reachable: bool,
}

/// HTTP Gossip manager
pub struct GossipManager {
    /// This node's ID
    node_id: String,
    /// HTTP client for making requests
    client: Client,
    /// Known peers: URL -> PeerInfo
    peers: RwLock<HashMap<String, PeerInfo>>,
    /// Recently seen transaction hashes (to avoid re-propagation)
    seen_txs: RwLock<HashSet<[u8; 32]>>,
    /// Recently seen block hashes
    seen_blocks: RwLock<HashSet<[u8; 32]>>,
    /// Node authentication manager
    node_auth: Arc<NodeAuthManager>,
    /// Maximum peers to maintain
    max_peers: usize,
    /// Gossip endpoint path
    gossip_path: String,
}

impl GossipManager {
    /// Create new gossip manager
    pub fn new(node_id: String, node_auth: Arc<NodeAuthManager>) -> Arc<Self> {
        let client = Client::builder()
            .timeout(Duration::from_secs(10))
            .connect_timeout(Duration::from_secs(5))
            .build()
            .expect("Failed to create HTTP client");

        Arc::new(Self {
            node_id,
            client,
            peers: RwLock::new(HashMap::new()),
            seen_txs: RwLock::new(HashSet::new()),
            seen_blocks: RwLock::new(HashSet::new()),
            node_auth,
            max_peers: 50,
            gossip_path: "/internal/gossip".to_string(),
        })
    }

    /// Initialize with bootstrap peers from environment
    pub async fn from_env(node_auth: Arc<NodeAuthManager>) -> Arc<Self> {
        let node_id = std::env::var("NODE_ID").unwrap_or_else(|_| "unknown".to_string());
        let manager = Self::new(node_id, node_auth);

        // Parse PEERS env var: "host1:port,host2:port,..."
        if let Ok(peers_str) = std::env::var("PEERS") {
            for peer in peers_str.split(',') {
                let peer = peer.trim();
                if !peer.is_empty() {
                    // Convert "host:port" to "http://host:rpc_port"
                    // P2P port -> RPC port mapping (30303 -> 8545)
                    let url = if peer.contains("://") {
                        peer.to_string()
                    } else {
                        // Assume format is "hostname:p2p_port", convert to RPC URL
                        let parts: Vec<&str> = peer.split(':').collect();
                        let host = parts[0];
                        // RPC is on port 8545 inside container
                        format!("http://{}:8545", host)
                    };

                    manager.add_peer(&url).await;
                }
            }
        }

        // Also check BOOTSTRAP_NODES for explicit RPC URLs
        if let Ok(bootstrap_str) = std::env::var("BOOTSTRAP_NODES") {
            for peer in bootstrap_str.split(',') {
                let peer = peer.trim();
                if !peer.is_empty() {
                    manager.add_peer(peer).await;
                }
            }
        }

        manager
    }

    /// Add a peer
    pub async fn add_peer(&self, url: &str) {
        let mut peers = self.peers.write().await;

        if peers.len() >= self.max_peers {
            // Remove least recently seen peer
            if let Some(oldest_url) = peers.iter()
                .min_by_key(|(_, info)| info.last_seen)
                .map(|(url, _)| url.clone())
            {
                peers.remove(&oldest_url);
            }
        }

        if !peers.contains_key(url) {
            info!("Adding peer: {}", url);
            peers.insert(url.to_string(), PeerInfo {
                url: url.to_string(),
                height: 0,
                last_seen: 0,
                failures: 0,
                reachable: false,
            });
        }
    }

    /// Remove a peer
    pub async fn remove_peer(&self, url: &str) {
        self.peers.write().await.remove(url);
    }

    /// Get list of peer URLs
    pub async fn get_peers(&self) -> Vec<String> {
        self.peers.read().await.keys().cloned().collect()
    }

    /// Get peer count
    pub async fn peer_count(&self) -> usize {
        self.peers.read().await.len()
    }

    /// Broadcast a transaction to all peers
    pub async fn broadcast_transaction(&self, tx: &Transaction) {
        // Check if we've already seen this tx
        {
            let mut seen = self.seen_txs.write().await;
            if seen.contains(&tx.tx_hash) {
                debug!("Already seen tx {}, skipping broadcast", hex::encode(&tx.tx_hash[..8]));
                return;
            }
            seen.insert(tx.tx_hash);

            // Limit seen set size
            if seen.len() > 10000 {
                seen.clear();
            }
        }

        let msg = GossipMessage::NewTransaction(tx.clone());
        self.broadcast_message(&msg).await;
    }

    /// Broadcast a block to all peers
    pub async fn broadcast_block(&self, block: &Block) {
        let block_hash = block.hash();

        // Check if we've already seen this block
        {
            let mut seen = self.seen_blocks.write().await;
            if seen.contains(&block_hash) {
                debug!("Already seen block {}, skipping broadcast", block.header.height);
                return;
            }
            seen.insert(block_hash);

            // Limit seen set size
            if seen.len() > 1000 {
                seen.clear();
            }
        }

        let msg = GossipMessage::NewBlock(block.clone());
        self.broadcast_message(&msg).await;
    }

    /// Broadcast a message to all peers
    async fn broadcast_message(&self, msg: &GossipMessage) {
        let peers: Vec<String> = self.peers.read().await.keys().cloned().collect();

        if peers.is_empty() {
            debug!("No peers to broadcast to");
            return;
        }

        debug!("Broadcasting {:?} to {} peers",
            match msg {
                GossipMessage::NewTransaction(_) => "NewTransaction",
                GossipMessage::NewBlock(_) => "NewBlock",
                _ => "Message",
            },
            peers.len()
        );

        // Send to all peers concurrently
        let futures: Vec<_> = peers.iter()
            .map(|peer_url| self.send_to_peer(peer_url, msg))
            .collect();

        let results = futures::future::join_all(futures).await;

        // Update peer status based on results
        let mut peers_lock = self.peers.write().await;
        for (url, result) in peers.iter().zip(results.iter()) {
            if let Some(peer) = peers_lock.get_mut(url) {
                match result {
                    Ok(_) => {
                        peer.failures = 0;
                        peer.reachable = true;
                        peer.last_seen = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap()
                            .as_secs();
                    }
                    Err(_) => {
                        peer.failures += 1;
                        if peer.failures > 5 {
                            peer.reachable = false;
                        }
                    }
                }
            }
        }
    }

    /// Send a message to a specific peer
    async fn send_to_peer(&self, peer_url: &str, msg: &GossipMessage) -> Result<GossipResponse, GossipError> {
        let url = format!("{}{}", peer_url, self.gossip_path);

        // Create signed message if node auth is enabled
        let body = serde_json::to_string(msg)
            .map_err(|e| GossipError::SerializationError(e.to_string()))?;

        let mut request = self.client.post(&url)
            .header("Content-Type", "application/json")
            .header("X-Node-ID", &self.node_id);

        // Add authentication header if enabled
        if self.node_auth.is_enabled() {
            if let Some(auth_header) = self.node_auth.create_auth_header(msg) {
                request = request.header("Authorization", auth_header);
            }
        }

        let response = request
            .body(body)
            .send()
            .await
            .map_err(|e| GossipError::NetworkError(e.to_string()))?;

        if !response.status().is_success() {
            return Err(GossipError::PeerError(format!(
                "Peer returned status {}", response.status()
            )));
        }

        let resp: GossipResponse = response.json().await
            .map_err(|e| GossipError::DeserializationError(e.to_string()))?;

        Ok(resp)
    }

    /// Request sync from a peer
    pub async fn request_sync(&self, peer_url: &str, from_height: u64) -> Result<Vec<Block>, GossipError> {
        let msg = GossipMessage::SyncRequest { from_height };
        let response = self.send_to_peer(peer_url, &msg).await?;

        match response.data {
            Some(GossipMessage::SyncResponse { blocks }) => Ok(blocks),
            _ => Err(GossipError::InvalidResponse),
        }
    }

    /// Ping a peer and get their height
    pub async fn ping_peer(&self, peer_url: &str, our_height: u64) -> Result<u64, GossipError> {
        let msg = GossipMessage::Ping {
            node_id: self.node_id.clone(),
            height: our_height,
        };

        let response = self.send_to_peer(peer_url, &msg).await?;

        match response.data {
            Some(GossipMessage::Pong { height, .. }) => {
                // Update peer height
                let mut peers = self.peers.write().await;
                if let Some(peer) = peers.get_mut(peer_url) {
                    peer.height = height;
                }
                Ok(height)
            }
            _ => Err(GossipError::InvalidResponse),
        }
    }

    /// Handle incoming gossip message
    pub async fn handle_message(&self, msg: GossipMessage, sender_node_id: Option<&str>) -> GossipResponse {
        match &msg {
            GossipMessage::NewTransaction(tx) => {
                debug!("Received transaction from {:?}", sender_node_id);
                // Return acknowledgment - actual processing happens in RPC layer
                GossipResponse::ok(None)
            }
            GossipMessage::NewBlock(block) => {
                debug!("Received block {} from {:?}", block.header.height, sender_node_id);
                // Return acknowledgment - actual processing happens in RPC layer
                GossipResponse::ok(None)
            }
            GossipMessage::Ping { node_id, height } => {
                debug!("Ping from {} at height {}", node_id, height);
                GossipResponse::ok(Some(GossipMessage::Pong {
                    node_id: self.node_id.clone(),
                    height: 0, // Will be filled by RPC handler
                }))
            }
            GossipMessage::SyncRequest { from_height } => {
                debug!("Sync request from height {} by {:?}", from_height, sender_node_id);
                // Return empty - actual blocks will be filled by RPC handler
                GossipResponse::ok(Some(GossipMessage::SyncResponse { blocks: vec![] }))
            }
            _ => GossipResponse::error("Unsupported message type"),
        }
    }

    /// Run periodic tasks (peer discovery, health checks)
    pub async fn run_maintenance(&self, our_height: u64) {
        let peers: Vec<String> = self.get_peers().await;

        for peer_url in peers {
            match self.ping_peer(&peer_url, our_height).await {
                Ok(peer_height) => {
                    debug!("Peer {} at height {}", peer_url, peer_height);
                }
                Err(e) => {
                    warn!("Failed to ping peer {}: {}", peer_url, e);
                }
            }
        }
    }
}

/// Gossip response
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GossipResponse {
    pub success: bool,
    pub error: Option<String>,
    pub data: Option<GossipMessage>,
}

impl GossipResponse {
    pub fn ok(data: Option<GossipMessage>) -> Self {
        Self {
            success: true,
            error: None,
            data,
        }
    }

    pub fn error(msg: &str) -> Self {
        Self {
            success: false,
            error: Some(msg.to_string()),
            data: None,
        }
    }
}

/// Gossip errors
#[derive(Debug, Clone)]
pub enum GossipError {
    NetworkError(String),
    SerializationError(String),
    DeserializationError(String),
    PeerError(String),
    InvalidResponse,
    AuthenticationFailed,
}

impl std::fmt::Display for GossipError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GossipError::NetworkError(e) => write!(f, "Network error: {}", e),
            GossipError::SerializationError(e) => write!(f, "Serialization error: {}", e),
            GossipError::DeserializationError(e) => write!(f, "Deserialization error: {}", e),
            GossipError::PeerError(e) => write!(f, "Peer error: {}", e),
            GossipError::InvalidResponse => write!(f, "Invalid response"),
            GossipError::AuthenticationFailed => write!(f, "Authentication failed"),
        }
    }
}

impl std::error::Error for GossipError {}
