//! Proof of Authority (PoA) Consensus
//!
//! Simple round-robin block production among authorized validators.
//! - Deterministic leader selection based on block height
//! - No mining required
//! - Fast finality (~1 second)
//! - Gossip-based block propagation

use std::sync::Arc;
use std::time::Duration;
use anyhow::{Result, anyhow};
use ed25519_dalek::{SigningKey, Signer, VerifyingKey};
use tokio::time::interval;
use tracing::{info, debug, warn};

use crate::core::types::{Hash, PublicKey, Signature, BlockHeight};
use crate::core::block::Block;
use crate::core::chain::Chain;
use crate::network::p2p::P2PNetwork;
use crate::network::gossip::GossipManager;

/// PoA Consensus configuration
pub struct PoAConsensus {
    /// This node's signing key (if validator)
    signing_key: Option<SigningKey>,

    /// This node's public key
    public_key: Option<PublicKey>,

    /// List of authorized validator public keys (derived from all validator keys)
    validators: Vec<PublicKey>,

    /// Block time in milliseconds
    block_time_ms: u64,

    /// Maximum transactions per block
    max_tx_per_block: usize,

    /// Gossip manager for block propagation
    gossip: Option<Arc<GossipManager>>,
}

impl PoAConsensus {
    /// Create new PoA consensus
    pub fn new(
        validator_key: Option<String>,
        validator_pubkeys: Vec<String>,
        block_time_ms: u64,
    ) -> Self {
        // Parse validator key if provided
        let (signing_key, public_key) = if let Some(key_hex) = validator_key {
            let key_hex = key_hex.strip_prefix("0x").unwrap_or(&key_hex);
            if let Ok(key_bytes) = hex::decode(key_hex) {
                if key_bytes.len() == 32 {
                    let mut seed = [0u8; 32];
                    seed.copy_from_slice(&key_bytes);
                    let signing_key = SigningKey::from_bytes(&seed);
                    let verifying_key = signing_key.verifying_key();
                    info!("Validator key loaded, public key: {}", hex::encode(verifying_key.to_bytes()));
                    (Some(signing_key), Some(verifying_key.to_bytes()))
                } else {
                    (None, None)
                }
            } else {
                (None, None)
            }
        } else {
            (None, None)
        };

        // Parse validator public keys from environment
        // If no explicit list, build from peer validator keys
        let mut validators: Vec<PublicKey> = validator_pubkeys
            .iter()
            .filter_map(|pk_hex| {
                let pk_hex = pk_hex.strip_prefix("0x").unwrap_or(pk_hex);
                hex::decode(pk_hex).ok().and_then(|bytes| {
                    if bytes.len() == 32 {
                        let mut pk = [0u8; 32];
                        pk.copy_from_slice(&bytes);
                        Some(pk)
                    } else {
                        None
                    }
                })
            })
            .collect();

        // If no validators configured, use hardcoded list for the 3 validators
        // These are derived from the VALIDATOR_KEYs in docker-compose
        if validators.is_empty() {
            // Derive public keys from known validator private keys
            let known_validator_keys = [
                "3b497e245ccca5774ff59ecc9b56e24d235004c15b86cf660d4f15cff6e94638", // node-1
                "63d4bcca861e528b2a4b54f55e106254854199d567f53712063befd208fe7ca2", // node-2
                "a258ec2d993e0203e207f5e550abcfc0ddeff327abc6a418945c2142d6d58db6", // node-3
            ];

            for key_hex in known_validator_keys {
                if let Ok(key_bytes) = hex::decode(key_hex) {
                    if key_bytes.len() == 32 {
                        let mut seed = [0u8; 32];
                        seed.copy_from_slice(&key_bytes);
                        let sk = SigningKey::from_bytes(&seed);
                        validators.push(sk.verifying_key().to_bytes());
                    }
                }
            }
        }

        // Sort validators for deterministic ordering across all nodes
        validators.sort();

        info!("PoA initialized with {} validators", validators.len());
        for (i, v) in validators.iter().enumerate() {
            info!("  Validator {}: {}", i, hex::encode(v));
        }

        Self {
            signing_key,
            public_key,
            validators,
            block_time_ms,
            max_tx_per_block: 1000,
            gossip: None,
        }
    }

    /// Set gossip manager
    pub fn with_gossip(mut self, gossip: Arc<GossipManager>) -> Self {
        self.gossip = Some(gossip);
        self
    }

    /// Check if this node is a validator
    pub fn is_validator(&self) -> bool {
        // A node is a validator if it has a signing key AND its public key is in the validators list
        if let Some(pk) = self.public_key {
            self.validators.contains(&pk)
        } else {
            false
        }
    }

    /// Get the leader for a given block height (round-robin)
    fn get_leader(&self, height: BlockHeight) -> Option<&PublicKey> {
        if self.validators.is_empty() {
            return None;
        }
        // Round-robin: height mod number_of_validators
        let index = (height as usize) % self.validators.len();
        Some(&self.validators[index])
    }

    /// Check if this node is the leader for a given height
    fn is_leader(&self, height: BlockHeight) -> bool {
        if let Some(pk) = self.public_key {
            if let Some(leader) = self.get_leader(height) {
                return &pk == leader;
            }
        }
        false
    }

    /// Get validator index for this node
    fn my_validator_index(&self) -> Option<usize> {
        self.public_key.and_then(|pk| self.validators.iter().position(|v| v == &pk))
    }

    /// Sign a block
    fn sign_block(&self, block: &mut Block) -> Result<()> {
        let signing_key = self.signing_key.as_ref()
            .ok_or(anyhow!("No signing key"))?;

        let block_hash = block.hash();
        let signature = signing_key.sign(&block_hash);
        block.set_signature(signature.to_bytes().to_vec());

        Ok(())
    }

    /// Verify block signature
    pub fn verify_block_signature(&self, block: &Block) -> bool {
        // Get expected leader
        let leader = match self.get_leader(block.header.height) {
            Some(l) => l,
            None => return false,
        };

        // Check validator matches expected leader
        if &block.header.validator != leader {
            return false;
        }

        // Verify signature
        let verifying_key = match VerifyingKey::from_bytes(leader) {
            Ok(k) => k,
            Err(_) => return false,
        };

        let sig_bytes: [u8; 64] = match block.signature.as_slice().try_into() {
            Ok(b) => b,
            Err(_) => return false,
        };
        let signature = ed25519_dalek::Signature::from_bytes(&sig_bytes);

        let block_hash = block.hash();
        verifying_key.verify_strict(&block_hash, &signature).is_ok()
    }

    /// Run consensus loop
    pub async fn run(self, chain: Arc<Chain>, network: Arc<P2PNetwork>) -> Result<()> {
        if !self.is_validator() {
            info!("Not a validator, running in observer mode (will sync via gossip)");
            return self.run_observer(chain, network).await;
        }

        let my_index = self.my_validator_index().unwrap_or(0);
        info!(
            "Running as validator {} (index {}/{})",
            hex::encode(self.public_key.unwrap()),
            my_index,
            self.validators.len()
        );

        let mut block_interval = interval(Duration::from_millis(self.block_time_ms));

        loop {
            block_interval.tick().await;

            let current_height = chain.height().await;
            let next_height = current_height + 1;

            // Check if we're the leader for next block
            if self.is_leader(next_height) {
                info!("Block {}: MY TURN - producing block", next_height);

                // Get pending transactions
                let transactions = chain.get_pending_transactions(self.max_tx_per_block).await;

                // Create block
                let prev_hash = chain.latest_hash().await;
                let validator = self.public_key.unwrap();
                let mut block = Block::new(
                    next_height,
                    prev_hash,
                    transactions.clone(),
                    validator,
                    chain.chain_id().to_string(),
                );

                // Sign block
                if let Err(e) = self.sign_block(&mut block) {
                    warn!("Failed to sign block: {}", e);
                    continue;
                }

                // Add to chain
                if let Err(e) = chain.add_block(block.clone()).await {
                    warn!("Failed to add block: {}", e);
                    continue;
                }

                info!(
                    "Block {} produced: {} with {} tx",
                    next_height,
                    hex::encode(&block.hash()[..8]),
                    block.transactions.len()
                );

                // Broadcast via gossip (HTTP-based)
                if let Some(gossip) = &self.gossip {
                    gossip.broadcast_block(&block).await;
                    debug!("Block {} broadcasted via gossip", next_height);
                }

                // Also broadcast to P2P network (for internal subscribers)
                if let Err(e) = network.broadcast_block(&block).await {
                    debug!("P2P broadcast skipped: {}", e);
                }
            } else {
                // Not our turn - try to sync missing blocks from peers
                let expected_leader = self.get_leader(next_height)
                    .map(|pk| hex::encode(&pk[..4]))
                    .unwrap_or_default();
                debug!(
                    "Block {}: not my turn (expected: {}...), syncing from peers",
                    next_height, expected_leader
                );

                // Try to sync from peers
                if let Some(gossip) = &self.gossip {
                    let peers = gossip.get_peers().await;
                    for peer_url in &peers {
                        // Ping to get peer height
                        match gossip.ping_peer(peer_url, current_height).await {
                            Ok(peer_height) => {
                                if peer_height > current_height {
                                    debug!(
                                        "Validator: peer {} at height {}, syncing blocks from {}",
                                        peer_url, peer_height, current_height + 1
                                    );

                                    match gossip.request_sync(peer_url, current_height + 1).await {
                                        Ok(blocks) => {
                                            for block in blocks {
                                                if self.verify_block_signature(&block) {
                                                    if let Ok(_) = chain.add_block(block.clone()).await {
                                                        info!(
                                                            "Validator: synced block {} from {}",
                                                            block.header.height, peer_url
                                                        );
                                                    }
                                                }
                                            }
                                            break; // Synced from one peer is enough
                                        }
                                        Err(e) => debug!("Sync from {} failed: {}", peer_url, e),
                                    }
                                }
                            }
                            Err(_) => continue,
                        }
                    }
                }
            }
        }
    }

    /// Run in observer mode (non-validator)
    /// Observers actively sync blocks from validators via HTTP gossip
    async fn run_observer(self, chain: Arc<Chain>, _network: Arc<P2PNetwork>) -> Result<()> {
        let gossip = match &self.gossip {
            Some(g) => g.clone(),
            None => {
                warn!("Observer has no gossip manager, cannot sync blocks");
                // Fall back to listening on P2P channel
                let mut rx = _network.subscribe_blocks();
                while let Ok(block) = rx.recv().await {
                    if self.verify_block_signature(&block) {
                        let _ = chain.add_block(block).await;
                    }
                }
                return Ok(());
            }
        };

        info!("Observer starting sync loop (polling peers every {}ms)", self.block_time_ms);

        let mut sync_interval = interval(Duration::from_millis(self.block_time_ms * 2));
        let mut _last_sync_height: u64 = 0;

        loop {
            sync_interval.tick().await;

            let current_height = chain.height().await;
            let peers = gossip.get_peers().await;

            if peers.is_empty() {
                debug!("Observer: no peers available for sync");
                continue;
            }

            // Try each peer until we get blocks
            for peer_url in &peers {
                // First, ping to get peer's height
                match gossip.ping_peer(peer_url, current_height).await {
                    Ok(peer_height) => {
                        if peer_height > current_height {
                            info!(
                                "Observer: peer {} is at height {}, we're at {} - syncing",
                                peer_url, peer_height, current_height
                            );

                            // Request missing blocks
                            match gossip.request_sync(peer_url, current_height + 1).await {
                                Ok(blocks) => {
                                    if blocks.is_empty() {
                                        debug!("Observer: no blocks received from {}", peer_url);
                                        continue;
                                    }

                                    info!("Observer: received {} blocks from {}", blocks.len(), peer_url);

                                    for block in blocks {
                                        // Verify signature before adding
                                        if !self.verify_block_signature(&block) {
                                            warn!(
                                                "Observer: block {} has invalid signature, skipping",
                                                block.header.height
                                            );
                                            continue;
                                        }

                                        match chain.add_block(block.clone()).await {
                                            Ok(_) => {
                                                info!(
                                                    "Observer: added block {} ({})",
                                                    block.header.height,
                                                    hex::encode(&block.hash()[..8])
                                                );
                                                _last_sync_height = block.header.height;
                                            }
                                            Err(e) => {
                                                debug!(
                                                    "Observer: failed to add block {}: {}",
                                                    block.header.height, e
                                                );
                                            }
                                        }
                                    }
                                    // Successfully synced from this peer, no need to try others
                                    break;
                                }
                                Err(e) => {
                                    debug!("Observer: sync from {} failed: {}", peer_url, e);
                                }
                            }
                        } else {
                            debug!("Observer: peer {} at height {}, we're at {} - up to date",
                                   peer_url, peer_height, current_height);
                        }
                    }
                    Err(e) => {
                        debug!("Observer: ping to {} failed: {}", peer_url, e);
                    }
                }
            }

            // Also listen for blocks pushed to us via gossip
            // (handled by RPC server's gossip_handler)
        }
    }
}

impl Clone for PoAConsensus {
    fn clone(&self) -> Self {
        Self {
            signing_key: self.signing_key.clone(),
            public_key: self.public_key,
            validators: self.validators.clone(),
            block_time_ms: self.block_time_ms,
            max_tx_per_block: self.max_tx_per_block,
            gossip: self.gossip.clone(),
        }
    }
}
