//! Node-to-node authentication
//!
//! Handles authentication between blockchain nodes using:
//! - Shared network secret (simple, for trusted networks)
//! - Node signatures (for public networks)

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use sha2::{Sha256, Digest};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};

type HmacSha256 = Hmac<Sha256>;

/// Node authentication manager
pub struct NodeAuthManager {
    /// This node's ID
    node_id: String,
    /// Shared network secret for HMAC signing
    network_secret: Option<String>,
    /// Message validity window in seconds
    validity_window_secs: u64,
}

/// Signed message wrapper for inter-node communication
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignedNodeMessage {
    /// Sender node ID
    pub node_id: String,
    /// Unix timestamp (seconds)
    pub timestamp: u64,
    /// Message payload (serialized)
    pub payload: String,
    /// HMAC signature
    pub signature: String,
}

impl NodeAuthManager {
    /// Create new node auth manager
    pub fn new(node_id: String, network_secret: Option<String>) -> Arc<Self> {
        Arc::new(Self {
            node_id,
            network_secret,
            validity_window_secs: 60, // Messages valid for 60 seconds
        })
    }

    /// Initialize from environment
    pub fn from_env() -> Arc<Self> {
        let node_id = std::env::var("NODE_ID").unwrap_or_else(|_| "unknown".to_string());
        let network_secret = std::env::var("NETWORK_SECRET").ok();

        Self::new(node_id, network_secret)
    }

    /// Get this node's ID
    pub fn node_id(&self) -> &str {
        &self.node_id
    }

    /// Check if authentication is enabled
    pub fn is_enabled(&self) -> bool {
        self.network_secret.is_some()
    }

    /// Sign a message for sending to other nodes
    pub fn sign_message<T: Serialize>(&self, payload: &T) -> Result<SignedNodeMessage, String> {
        let secret = self.network_secret.as_ref()
            .ok_or_else(|| "Network secret not configured".to_string())?;

        let payload_json = serde_json::to_string(payload)
            .map_err(|e| format!("Serialization error: {}", e))?;

        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();

        // Create signature: HMAC(secret, node_id|timestamp|payload)
        let sign_data = format!("{}|{}|{}", self.node_id, timestamp, payload_json);
        let signature = self.compute_hmac(secret, &sign_data);

        Ok(SignedNodeMessage {
            node_id: self.node_id.clone(),
            timestamp,
            payload: payload_json,
            signature,
        })
    }

    /// Verify a signed message from another node
    pub fn verify_message(&self, msg: &SignedNodeMessage) -> Result<(), NodeAuthError> {
        let secret = self.network_secret.as_ref()
            .ok_or(NodeAuthError::NotConfigured)?;

        // Check timestamp
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();

        if now > msg.timestamp + self.validity_window_secs {
            return Err(NodeAuthError::MessageExpired);
        }

        if msg.timestamp > now + 10 {
            // Allow 10 seconds clock skew in the future
            return Err(NodeAuthError::InvalidTimestamp);
        }

        // Verify signature
        let sign_data = format!("{}|{}|{}", msg.node_id, msg.timestamp, msg.payload);
        let expected_sig = self.compute_hmac(secret, &sign_data);

        if msg.signature != expected_sig {
            return Err(NodeAuthError::InvalidSignature);
        }

        Ok(())
    }

    /// Compute HMAC-SHA256
    fn compute_hmac(&self, secret: &str, data: &str) -> String {
        let mut mac = HmacSha256::new_from_slice(secret.as_bytes())
            .expect("HMAC can take key of any size");
        mac.update(data.as_bytes());
        hex::encode(mac.finalize().into_bytes())
    }

    /// Create authorization header value
    pub fn create_auth_header<T: Serialize>(&self, payload: &T) -> Option<String> {
        self.sign_message(payload).ok().map(|msg| {
            // Format: SLIM-NODE node_id:timestamp:signature
            format!("SLIM-NODE {}:{}:{}", msg.node_id, msg.timestamp, msg.signature)
        })
    }

    /// Parse and verify authorization header
    pub fn verify_auth_header(&self, header: &str, payload: &str) -> Result<String, NodeAuthError> {
        if !header.starts_with("SLIM-NODE ") {
            return Err(NodeAuthError::InvalidFormat);
        }

        let parts: Vec<&str> = header[10..].split(':').collect();
        if parts.len() != 3 {
            return Err(NodeAuthError::InvalidFormat);
        }

        let node_id = parts[0].to_string();
        let timestamp: u64 = parts[1].parse()
            .map_err(|_| NodeAuthError::InvalidFormat)?;
        let signature = parts[2].to_string();

        let msg = SignedNodeMessage {
            node_id: node_id.clone(),
            timestamp,
            payload: payload.to_string(),
            signature,
        };

        self.verify_message(&msg)?;
        Ok(node_id)
    }
}

/// Node authentication errors
#[derive(Debug, Clone)]
pub enum NodeAuthError {
    NotConfigured,
    InvalidFormat,
    InvalidSignature,
    InvalidTimestamp,
    MessageExpired,
}

impl std::fmt::Display for NodeAuthError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NodeAuthError::NotConfigured => write!(f, "Node authentication not configured"),
            NodeAuthError::InvalidFormat => write!(f, "Invalid auth header format"),
            NodeAuthError::InvalidSignature => write!(f, "Invalid signature"),
            NodeAuthError::InvalidTimestamp => write!(f, "Invalid timestamp"),
            NodeAuthError::MessageExpired => write!(f, "Message expired"),
        }
    }
}

impl std::error::Error for NodeAuthError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sign_and_verify() {
        let auth = NodeAuthManager::new(
            "node-1".to_string(),
            Some("secret123".to_string()),
        );

        let payload = serde_json::json!({"type": "tx", "data": "test"});
        let signed = auth.sign_message(&payload).unwrap();

        // Should verify successfully
        let result = auth.verify_message(&signed);
        assert!(result.is_ok());
    }

    #[test]
    fn test_invalid_signature() {
        let auth = NodeAuthManager::new(
            "node-1".to_string(),
            Some("secret123".to_string()),
        );

        let payload = serde_json::json!({"type": "tx", "data": "test"});
        let mut signed = auth.sign_message(&payload).unwrap();

        // Tamper with signature
        signed.signature = "invalid".to_string();

        let result = auth.verify_message(&signed);
        assert!(matches!(result, Err(NodeAuthError::InvalidSignature)));
    }
}
