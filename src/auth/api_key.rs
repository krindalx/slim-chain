//! API Key authentication for external clients
//!
//! Validates X-API-Key header against configured keys.
//! Supports multiple API keys for different tenants.

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use serde::{Deserialize, Serialize};
use sha2::{Sha256, Digest};

/// API Key entry with metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiKeyEntry {
    /// Hashed API key (we don't store plaintext)
    pub key_hash: String,
    /// Tenant/client identifier
    pub tenant_id: String,
    /// Human-readable name
    pub name: String,
    /// Whether this key is active
    pub active: bool,
    /// Rate limit (requests per minute), 0 = unlimited
    pub rate_limit: u32,
    /// Permissions: "read", "write", "admin"
    pub permissions: Vec<String>,
}

/// API Key manager
pub struct ApiKeyManager {
    /// Map of key_hash -> ApiKeyEntry
    keys: RwLock<HashMap<String, ApiKeyEntry>>,
    /// Whether API key auth is required (can be disabled for internal use)
    required: bool,
}

impl ApiKeyManager {
    /// Create new API key manager
    pub fn new(required: bool) -> Arc<Self> {
        Arc::new(Self {
            keys: RwLock::new(HashMap::new()),
            required,
        })
    }

    /// Initialize from environment variable
    /// Format: key1:tenant1:name1,key2:tenant2:name2
    pub async fn from_env(required: bool) -> Arc<Self> {
        let manager = Self::new(required);

        if let Ok(keys_str) = std::env::var("API_KEYS") {
            for entry in keys_str.split(',') {
                let parts: Vec<&str> = entry.split(':').collect();
                if parts.len() >= 2 {
                    let key = parts[0].trim();
                    let tenant_id = parts[1].trim();
                    let name = parts.get(2).map(|s| s.trim()).unwrap_or(tenant_id);

                    manager.add_key(
                        key,
                        tenant_id.to_string(),
                        name.to_string(),
                        vec!["read".to_string(), "write".to_string()],
                    ).await;
                }
            }
        }

        // Also check for single API_KEY env var (simpler setup)
        if let Ok(single_key) = std::env::var("API_KEY") {
            manager.add_key(
                &single_key,
                "default".to_string(),
                "Default API Key".to_string(),
                vec!["read".to_string(), "write".to_string()],
            ).await;
        }

        manager
    }

    /// Hash an API key
    fn hash_key(key: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(key.as_bytes());
        hex::encode(hasher.finalize())
    }

    /// Add an API key
    pub async fn add_key(
        &self,
        key: &str,
        tenant_id: String,
        name: String,
        permissions: Vec<String>,
    ) {
        let key_hash = Self::hash_key(key);
        let entry = ApiKeyEntry {
            key_hash: key_hash.clone(),
            tenant_id,
            name,
            active: true,
            rate_limit: 0, // Unlimited by default
            permissions,
        };

        self.keys.write().await.insert(key_hash, entry);
    }

    /// Validate an API key, returns tenant info if valid
    pub async fn validate(&self, key: &str) -> Result<ApiKeyEntry, AuthError> {
        // If auth not required, return a default entry
        if !self.required {
            return Ok(ApiKeyEntry {
                key_hash: "none".to_string(),
                tenant_id: "anonymous".to_string(),
                name: "Anonymous".to_string(),
                active: true,
                rate_limit: 0,
                permissions: vec!["read".to_string(), "write".to_string()],
            });
        }

        if key.is_empty() {
            return Err(AuthError::MissingApiKey);
        }

        let key_hash = Self::hash_key(key);
        let keys = self.keys.read().await;

        match keys.get(&key_hash) {
            Some(entry) => {
                if entry.active {
                    Ok(entry.clone())
                } else {
                    Err(AuthError::KeyDisabled)
                }
            }
            None => Err(AuthError::InvalidApiKey),
        }
    }

    /// Check if a key has a specific permission
    pub async fn has_permission(&self, key: &str, permission: &str) -> bool {
        match self.validate(key).await {
            Ok(entry) => entry.permissions.contains(&permission.to_string()),
            Err(_) => false,
        }
    }

    /// Get number of registered keys
    pub async fn key_count(&self) -> usize {
        self.keys.read().await.len()
    }

    /// Check if auth is required
    pub fn is_required(&self) -> bool {
        self.required
    }
}

/// Authentication errors
#[derive(Debug, Clone)]
pub enum AuthError {
    MissingApiKey,
    InvalidApiKey,
    KeyDisabled,
    InsufficientPermissions,
}

impl std::fmt::Display for AuthError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AuthError::MissingApiKey => write!(f, "Missing API key"),
            AuthError::InvalidApiKey => write!(f, "Invalid API key"),
            AuthError::KeyDisabled => write!(f, "API key is disabled"),
            AuthError::InsufficientPermissions => write!(f, "Insufficient permissions"),
        }
    }
}

impl std::error::Error for AuthError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_api_key_validation() {
        let manager = ApiKeyManager::new(true);

        // Add a key
        manager.add_key(
            "test-key-123",
            "tenant-1".to_string(),
            "Test Key".to_string(),
            vec!["read".to_string(), "write".to_string()],
        ).await;

        // Valid key
        let result = manager.validate("test-key-123").await;
        assert!(result.is_ok());
        assert_eq!(result.unwrap().tenant_id, "tenant-1");

        // Invalid key
        let result = manager.validate("wrong-key").await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_auth_not_required() {
        let manager = ApiKeyManager::new(false);

        // Should pass without any key
        let result = manager.validate("").await;
        assert!(result.is_ok());
    }
}
