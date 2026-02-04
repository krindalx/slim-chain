//! SLIM-CHAIN Node
//! AI-native blockchain with SLIM-RPC protocol

mod core;
mod consensus;
mod network;
mod rpc;
mod storage;
mod slim_rpc;
mod auth;

use anyhow::Result;
use tracing::{info, Level};
use tracing_subscriber::FmtSubscriber;

use crate::core::chain::Chain;
use crate::consensus::poa::PoAConsensus;
use crate::network::p2p::P2PNetwork;
use crate::rpc::server::RpcServer;
use crate::storage::rocks::RocksStorage;
use crate::auth::api_key::ApiKeyManager;
use crate::auth::node_auth::NodeAuthManager;
use crate::network::gossip::GossipManager;

#[tokio::main]
async fn main() -> Result<()> {
    let _subscriber = FmtSubscriber::builder()
        .with_max_level(Level::INFO)
        .with_target(false)
        .pretty()
        .init();

    info!("Starting SLIM-CHAIN node v{}", env!("CARGO_PKG_VERSION"));

    let config = load_config()?;

    let storage = RocksStorage::new(&config.data_dir)?;
    info!("Storage initialized at {}", config.data_dir);

    let chain = Chain::new(storage, config.chain_id.clone())?;
    info!("Chain initialized: {}", config.chain_id);

    // Initialize authentication first (needed for gossip)
    let api_key_required = std::env::var("API_KEY_REQUIRED")
        .map(|v| v == "true" || v == "1")
        .unwrap_or(true);
    let api_key_manager = ApiKeyManager::from_env(api_key_required).await;
    info!("API key auth: {}", if api_key_required { "required" } else { "disabled" });

    let node_auth = NodeAuthManager::from_env();
    info!("Node auth: {}", if node_auth.is_enabled() { "enabled" } else { "disabled" });

    let gossip = GossipManager::from_env(node_auth.clone()).await;
    info!("Gossip initialized with {} peers", gossip.peer_count().await);

    // Initialize consensus with gossip manager
    let consensus = PoAConsensus::new(
        config.validator_key.clone(),
        config.validators.clone(),
        config.block_time_ms,
    ).with_gossip(gossip.clone());
    info!("PoA consensus initialized with gossip support");

    let network = P2PNetwork::new(config.p2p_port, config.bootstrap_nodes.clone()).await?;
    info!("P2P network on port {}", config.p2p_port);

    let rpc_server = RpcServer::new(
        chain.clone(),
        consensus.clone(),
        api_key_manager,
        node_auth,
        gossip.clone(),
        config.rpc_port,
    );
    info!("RPC server on port {}", config.rpc_port);

    let network_clone = network.clone();
    tokio::select! {
        result = rpc_server.run() => {
            if let Err(e) = result { tracing::error!("RPC error: {}", e); }
        }
        result = network.run() => {
            if let Err(e) = result { tracing::error!("P2P error: {}", e); }
        }
        result = consensus.run(chain.clone(), network_clone) => {
            if let Err(e) = result { tracing::error!("Consensus error: {}", e); }
        }
        _ = tokio::signal::ctrl_c() => {
            info!("Shutting down...");
        }
    }

    Ok(())
}

#[derive(Debug, Clone)]
struct Config {
    chain_id: String,
    data_dir: String,
    p2p_port: u16,
    rpc_port: u16,
    validator_key: Option<String>,
    validators: Vec<String>,
    bootstrap_nodes: Vec<String>,
    block_time_ms: u64,
}

fn load_config() -> Result<Config> {
    dotenvy::dotenv().ok();

    Ok(Config {
        chain_id: std::env::var("CHAIN_ID").unwrap_or_else(|_| "slim-testnet".to_string()),
        data_dir: std::env::var("DATA_DIR").unwrap_or_else(|_| "./data".to_string()),
        p2p_port: std::env::var("P2P_PORT").unwrap_or_else(|_| "30303".to_string()).parse()?,
        rpc_port: std::env::var("RPC_PORT").unwrap_or_else(|_| "8545".to_string()).parse()?,
        validator_key: std::env::var("VALIDATOR_KEY").ok(),
        validators: std::env::var("VALIDATORS").unwrap_or_default().split(',').filter(|s| !s.is_empty()).map(String::from).collect(),
        bootstrap_nodes: std::env::var("BOOTSTRAP_NODES").unwrap_or_default().split(',').filter(|s| !s.is_empty()).map(String::from).collect(),
        block_time_ms: std::env::var("BLOCK_TIME_MS").unwrap_or_else(|_| "1000".to_string()).parse()?,
    })
}
