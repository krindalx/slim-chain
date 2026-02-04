//! HTTP RPC Server with authentication and gossip

use std::sync::Arc;
use std::net::SocketAddr;
use anyhow::Result;
use axum::{
    Router,
    routing::{get, post},
    extract::{State, Json},
    http::{StatusCode, HeaderMap, header},
    response::{IntoResponse, Response},
    middleware::{self, Next},
};
use axum::extract::Request;
use tower_http::cors::{CorsLayer, Any};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tracing::{info, debug, warn};

use crate::core::chain::Chain;
use crate::core::transaction::TxSubmitRequest;
use crate::consensus::poa::PoAConsensus;
use crate::auth::api_key::ApiKeyManager;
use crate::auth::node_auth::NodeAuthManager;
use crate::network::gossip::{GossipManager, GossipMessage, GossipResponse};

pub struct RpcState {
    pub chain: Arc<Chain>,
    pub consensus: PoAConsensus,
    pub api_key_manager: Arc<ApiKeyManager>,
    pub node_auth: Arc<NodeAuthManager>,
    pub gossip: Arc<GossipManager>,
}

pub struct RpcServer {
    chain: Arc<Chain>,
    consensus: PoAConsensus,
    api_key_manager: Arc<ApiKeyManager>,
    node_auth: Arc<NodeAuthManager>,
    gossip: Arc<GossipManager>,
    port: u16,
}

impl RpcServer {
    pub fn new(
        chain: Arc<Chain>,
        consensus: PoAConsensus,
        api_key_manager: Arc<ApiKeyManager>,
        node_auth: Arc<NodeAuthManager>,
        gossip: Arc<GossipManager>,
        port: u16,
    ) -> Self {
        Self { chain, consensus, api_key_manager, node_auth, gossip, port }
    }

    pub async fn run(self) -> Result<()> {
        let state = Arc::new(RpcState {
            chain: self.chain,
            consensus: self.consensus,
            api_key_manager: self.api_key_manager,
            node_auth: self.node_auth,
            gossip: self.gossip,
        });

        let cors = CorsLayer::new()
            .allow_origin(Any)
            .allow_methods(Any)
            .allow_headers(Any);

        let public_routes = Router::new()
            .route("/health", get(health))
            .route("/", get(node_info))
            .route("/chain/info", get(chain_info))
            .route("/verify/:hash", get(verify_hash));

        let protected_routes = Router::new()
            .route("/rpc", post(rpc_handler))
            .route("/tx/submit", post(submit_tx))
            .route("/tx/:hash", get(get_tx))
            .route("/chain/block/:id", get(get_block))
            .route_layer(middleware::from_fn_with_state(state.clone(), api_key_middleware));

        let internal_routes = Router::new()
            .route("/internal/gossip", post(gossip_handler))
            .route("/internal/sync", post(sync_handler))
            .route_layer(middleware::from_fn_with_state(state.clone(), node_auth_middleware));

        let app = Router::new()
            .merge(public_routes)
            .merge(protected_routes)
            .merge(internal_routes)
            .layer(cors)
            .with_state(state);

        let addr = SocketAddr::from(([0, 0, 0, 0], self.port));
        info!("RPC server listening on {}", addr);

        let listener = tokio::net::TcpListener::bind(addr).await?;
        axum::serve(listener, app).await?;

        Ok(())
    }
}

async fn api_key_middleware(
    State(state): State<Arc<RpcState>>,
    headers: HeaderMap,
    request: Request,
    next: Next,
) -> Response {
    let api_key = headers.get("X-API-Key").and_then(|v| v.to_str().ok()).unwrap_or("");

    match state.api_key_manager.validate(api_key).await {
        Ok(entry) => {
            debug!("API key validated for tenant: {}", entry.tenant_id);
            next.run(request).await
        }
        Err(e) => {
            warn!("API key validation failed: {}", e);
            (StatusCode::UNAUTHORIZED, Json(json!({"error": "Unauthorized", "message": e.to_string()}))).into_response()
        }
    }
}

async fn node_auth_middleware(
    State(state): State<Arc<RpcState>>,
    headers: HeaderMap,
    request: Request,
    next: Next,
) -> Response {
    if !state.node_auth.is_enabled() {
        return next.run(request).await;
    }

    let auth_header = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).unwrap_or("");

    if auth_header.is_empty() || !auth_header.starts_with("SLIM-NODE ") {
        return (StatusCode::UNAUTHORIZED, Json(json!({"error": "Unauthorized", "message": "Invalid node authentication"}))).into_response();
    }

    next.run(request).await
}

async fn health() -> impl IntoResponse {
    Json(json!({"status": "ok", "version": env!("CARGO_PKG_VERSION")}))
}

async fn node_info() -> impl IntoResponse {
    Json(json!({
        "name": "SLIM-CHAIN",
        "version": env!("CARGO_PKG_VERSION"),
        "description": "AI-native blockchain with SLIM-RPC protocol",
        "rpc_endpoint": "/rpc",
        "protocols": ["slim-rpc/1.0", "json-rpc/2.0"]
    }))
}

async fn chain_info(State(state): State<Arc<RpcState>>) -> impl IntoResponse {
    Json(state.chain.info().await)
}

async fn get_block(
    State(state): State<Arc<RpcState>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> impl IntoResponse {
    if let Ok(height) = id.parse::<u64>() {
        return match state.chain.get_block_by_height(height) {
            Ok(Some(block)) => Json(json!({"block": crate::core::block::BlockInfo::from(&block), "transactions": block.transactions.len()})).into_response(),
            Ok(None) => (StatusCode::NOT_FOUND, Json(json!({"error": "Block not found"}))).into_response(),
            Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"error": e.to_string()}))).into_response(),
        };
    }
    if let Ok(hash) = crate::core::types::hex_to_hash(&id) {
        return match state.chain.get_block_by_hash(&hash) {
            Ok(Some(block)) => Json(json!({"block": crate::core::block::BlockInfo::from(&block), "transactions": block.transactions.len()})).into_response(),
            Ok(None) => (StatusCode::NOT_FOUND, Json(json!({"error": "Block not found"}))).into_response(),
            Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"error": e.to_string()}))).into_response(),
        };
    }
    (StatusCode::BAD_REQUEST, Json(json!({"error": "Invalid block ID"}))).into_response()
}

async fn submit_tx(State(state): State<Arc<RpcState>>, Json(req): Json<TxSubmitRequest>) -> impl IntoResponse {
    match req.to_transaction() {
        Ok(tx) => match state.chain.add_transaction(tx.clone()).await {
            Ok(tx_hash) => {
                state.gossip.broadcast_transaction(&tx).await;
                Json(json!({"tx_hash": hex::encode(tx_hash), "status": "pending", "propagated": true})).into_response()
            }
            Err(e) => (StatusCode::BAD_REQUEST, Json(json!({"error": e.to_string()}))).into_response(),
        },
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({"error": e}))).into_response(),
    }
}

async fn get_tx(State(state): State<Arc<RpcState>>, axum::extract::Path(hash): axum::extract::Path<String>) -> impl IntoResponse {
    let tx_hash = match crate::core::types::hex_to_hash(&hash) {
        Ok(h) => h,
        Err(_) => return (StatusCode::BAD_REQUEST, Json(json!({"error": "Invalid hash"}))).into_response(),
    };
    match state.chain.get_transaction(&tx_hash) {
        Ok(Some(tx)) => {
            let block_height = state.chain.get_tx_block_height(&tx_hash).ok().flatten();
            Json(json!({
                "tx_hash": hex::encode(tx.tx_hash),
                "data_hash": hex::encode(tx.data_hash),
                "signature": base64::encode(&tx.signature),
                "public_key": hex::encode(tx.public_key),
                "timestamp": tx.timestamp,
                "block_height": block_height,
                "metadata": tx.metadata
            })).into_response()
        }
        Ok(None) => (StatusCode::NOT_FOUND, Json(json!({"error": "Transaction not found"}))).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"error": e.to_string()}))).into_response(),
    }
}

async fn verify_hash(State(state): State<Arc<RpcState>>, axum::extract::Path(hash): axum::extract::Path<String>) -> impl IntoResponse {
    let data_hash = match crate::core::types::hex_to_hash(&hash) {
        Ok(h) => h,
        Err(_) => return (StatusCode::BAD_REQUEST, Json(json!({"error": "Invalid hash"}))).into_response(),
    };
    match state.chain.verify_hash(&data_hash) {
        Ok(Some(result)) => Json(json!(result)).into_response(),
        Ok(None) => Json(json!({"found": false, "hash": hash})).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"error": e.to_string()}))).into_response(),
    }
}

async fn rpc_handler(State(state): State<Arc<RpcState>>, headers: HeaderMap, body: String) -> impl IntoResponse {
    let content_type = headers.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("application/json");
    if content_type.contains("slim-rpc") {
        handle_slim_rpc(&body).await
    } else {
        handle_json_rpc(&state, &body).await
    }
}

async fn handle_json_rpc(state: &RpcState, body: &str) -> Response {
    let req: JsonRpcRequest = match serde_json::from_str(body) {
        Ok(r) => r,
        Err(e) => return Json(json!({"jsonrpc": "2.0", "error": {"code": -32700, "message": format!("Parse error: {}", e)}, "id": null})).into_response(),
    };

    let result = match req.method.as_str() {
        "chain_info" => Ok(json!(state.chain.info().await)),
        "tx_submit" => {
            match serde_json::from_value::<TxSubmitRequest>(req.params.clone()) {
                Ok(params) => match params.to_transaction() {
                    Ok(tx) => match state.chain.add_transaction(tx.clone()).await {
                        Ok(tx_hash) => {
                            state.gossip.broadcast_transaction(&tx).await;
                            Ok(json!({"tx_hash": hex::encode(tx_hash), "status": "pending", "propagated": true}))
                        }
                        Err(e) => Err((-32000, e.to_string())),
                    },
                    Err(e) => Err((-32602, e)),
                },
                Err(e) => Err((-32602, format!("Invalid params: {}", e))),
            }
        }
        "tx_verify" => {
            let hash = req.params.get("hash").and_then(|v| v.as_str()).unwrap_or("");
            match crate::core::types::hex_to_hash(hash) {
                Ok(data_hash) => match state.chain.verify_hash(&data_hash) {
                    Ok(Some(result)) => Ok(json!(result)),
                    Ok(None) => Ok(json!({"found": false})),
                    Err(e) => Err((-32603, e.to_string())),
                },
                Err(_) => Err((-32602, "Invalid hash".to_string())),
            }
        }
        _ => Err((-32601, format!("Method not found: {}", req.method))),
    };

    match result {
        Ok(r) => Json(JsonRpcResponse::success(req.id, r)).into_response(),
        Err((code, msg)) => Json(JsonRpcResponse::error(req.id, code, &msg)).into_response(),
    }
}

async fn handle_slim_rpc(body: &str) -> Response {
    let parts: Vec<&str> = body.trim_matches(|c| c == '{' || c == '}').split('|').collect();
    if parts.len() < 4 {
        return (StatusCode::BAD_REQUEST, [(header::CONTENT_TYPE, "application/slim-rpc")], "{1.0|!error|{code:#-32700}|}").into_response();
    }
    let response = format!("{{1.0|{{status:ok,method:{}}}|{}}}", parts[1], parts[3]);
    (StatusCode::OK, [(header::CONTENT_TYPE, "application/slim-rpc")], response).into_response()
}

async fn gossip_handler(State(state): State<Arc<RpcState>>, headers: HeaderMap, Json(msg): Json<GossipMessage>) -> impl IntoResponse {
    let sender = headers.get("X-Node-ID").and_then(|v| v.to_str().ok());
    debug!("Received gossip from {:?}", sender);

    match &msg {
        GossipMessage::NewTransaction(tx) => { let _ = state.chain.add_transaction(tx.clone()).await; Json(GossipResponse::ok(None)) }
        GossipMessage::NewBlock(block) => { let _ = state.chain.add_block(block.clone()); Json(GossipResponse::ok(None)) }
        GossipMessage::Ping { .. } => {
            let height = state.chain.info().await.height;
            Json(GossipResponse::ok(Some(GossipMessage::Pong { node_id: state.node_auth.node_id().to_string(), height })))
        }
        GossipMessage::SyncRequest { from_height } => {
            let mut blocks = Vec::new();
            let current = state.chain.info().await.height;
            for h in *from_height..=current {
                if let Ok(Some(b)) = state.chain.get_block_by_height(h) { blocks.push(b); }
                if blocks.len() >= 100 { break; }
            }
            Json(GossipResponse::ok(Some(GossipMessage::SyncResponse { blocks })))
        }
        _ => Json(GossipResponse::error("Unsupported")),
    }
}

async fn sync_handler(State(state): State<Arc<RpcState>>, Json(req): Json<SyncRequest>) -> impl IntoResponse {
    let mut blocks = Vec::new();
    let current = state.chain.info().await.height;
    for h in req.from_height..=current {
        if let Ok(Some(b)) = state.chain.get_block_by_height(h) { blocks.push(b); }
        if blocks.len() >= req.max_blocks.unwrap_or(100) as usize { break; }
    }
    Json(SyncResponse { blocks, current_height: current })
}

#[derive(Debug, Deserialize)]
struct SyncRequest { from_height: u64, max_blocks: Option<u32> }

#[derive(Debug, Serialize)]
struct SyncResponse { blocks: Vec<crate::core::block::Block>, current_height: u64 }

#[derive(Debug, Deserialize)]
struct JsonRpcRequest {
    #[allow(dead_code)] jsonrpc: String,
    method: String,
    #[serde(default)] params: Value,
    id: Value,
}

#[derive(Debug, Serialize)]
struct JsonRpcResponse {
    jsonrpc: String,
    #[serde(skip_serializing_if = "Option::is_none")] result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")] error: Option<JsonRpcError>,
    id: Value,
}

#[derive(Debug, Serialize)]
struct JsonRpcError { code: i32, message: String }

impl JsonRpcResponse {
    fn success(id: Value, result: Value) -> Self { Self { jsonrpc: "2.0".to_string(), result: Some(result), error: None, id } }
    fn error(id: Value, code: i32, message: &str) -> Self { Self { jsonrpc: "2.0".to_string(), result: None, error: Some(JsonRpcError { code, message: message.to_string() }), id } }
}
