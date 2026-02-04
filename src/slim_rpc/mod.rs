//! SLIM-RPC Protocol Implementation
//!
//! This module provides encoding/decoding for the SLIM-RPC protocol.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// SLIM-RPC protocol version
pub const VERSION: &str = "1.0";

/// SLIM-RPC Request
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlimRpcRequest {
    pub version: String,
    pub method: String,
    pub params: Value,
    pub id: Value,
}

/// SLIM-RPC Response
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlimRpcResponse {
    pub version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<SlimRpcError>,
    pub id: Value,
}

/// SLIM-RPC Error
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlimRpcError {
    pub code: i32,
    pub message: String,
}

impl SlimRpcRequest {
    /// Parse from SLIM format
    /// Format: {version|method|params|id}
    pub fn from_slim(s: &str) -> Result<Self, String> {
        let s = s.trim();
        if !s.starts_with('{') || !s.ends_with('}') {
            return Err("Invalid SLIM-RPC format: must be wrapped in {}".to_string());
        }

        let inner = &s[1..s.len()-1];
        let parts: Vec<&str> = inner.splitn(4, '|').collect();

        if parts.len() < 4 {
            return Err("Invalid SLIM-RPC format: expected 4 parts".to_string());
        }

        let version = parts[0].to_string();
        let method = parts[1].to_string();
        let params_str = parts[2];
        let id_str = parts[3];

        // Parse params from SLIM to JSON
        let params = parse_slim_value(params_str)?;

        // Parse id
        let id = parse_slim_value(id_str)?;

        Ok(Self {
            version,
            method,
            params,
            id,
        })
    }

    /// Convert to SLIM format
    pub fn to_slim(&self) -> String {
        format!(
            "{{{}|{}|{}|{}}}",
            self.version,
            self.method,
            value_to_slim(&self.params),
            value_to_slim(&self.id)
        )
    }
}

impl SlimRpcResponse {
    /// Create success response
    pub fn success(id: Value, result: Value) -> Self {
        Self {
            version: VERSION.to_string(),
            result: Some(result),
            error: None,
            id,
        }
    }

    /// Create error response
    pub fn error(id: Value, code: i32, message: &str) -> Self {
        Self {
            version: VERSION.to_string(),
            result: None,
            error: Some(SlimRpcError {
                code,
                message: message.to_string(),
            }),
            id,
        }
    }

    /// Convert to SLIM format
    pub fn to_slim(&self) -> String {
        if let Some(ref err) = self.error {
            format!(
                "{{{}|!error|{{code:#{}message:{}}}|{}}}",
                self.version,
                err.code,
                err.message,
                value_to_slim(&self.id)
            )
        } else {
            format!(
                "{{{}|{}|{}}}",
                self.version,
                value_to_slim(self.result.as_ref().unwrap_or(&Value::Null)),
                value_to_slim(&self.id)
            )
        }
    }
}

/// Parse a SLIM value to JSON Value
fn parse_slim_value(s: &str) -> Result<Value, String> {
    let s = s.trim();

    if s.is_empty() {
        return Ok(Value::Null);
    }

    // Number: #42 or #3.14
    if s.starts_with('#') {
        let num_str = &s[1..];
        if num_str.contains('.') {
            return num_str.parse::<f64>()
                .map(|n| Value::Number(serde_json::Number::from_f64(n).unwrap()))
                .map_err(|e| format!("Invalid number: {}", e));
        } else {
            return num_str.parse::<i64>()
                .map(Value::from)
                .map_err(|e| format!("Invalid number: {}", e));
        }
    }

    // Boolean: ?T or ?F
    if s == "?T" {
        return Ok(Value::Bool(true));
    }
    if s == "?F" {
        return Ok(Value::Bool(false));
    }

    // Null: !null
    if s == "!null" {
        return Ok(Value::Null);
    }

    // Object: {key:value,...}
    if s.starts_with('{') && s.ends_with('}') {
        let inner = &s[1..s.len()-1];
        let mut map = serde_json::Map::new();

        // Simple key:value parsing (doesn't handle nested objects well)
        for pair in inner.split(',') {
            if let Some(colon_pos) = pair.find(':') {
                let key = pair[..colon_pos].trim().to_string();
                let value_str = &pair[colon_pos+1..];
                let value = parse_slim_value(value_str)?;
                map.insert(key, value);
            }
        }

        return Ok(Value::Object(map));
    }

    // Array: @[elem;elem;...]
    if s.starts_with("@[") && s.ends_with(']') {
        let inner = &s[2..s.len()-1];
        let mut arr = Vec::new();

        for elem in inner.split(';') {
            arr.push(parse_slim_value(elem)?);
        }

        return Ok(Value::Array(arr));
    }

    // Quoted string: "text"
    if s.starts_with('"') && s.ends_with('"') {
        return Ok(Value::String(s[1..s.len()-1].to_string()));
    }

    // Unquoted string
    Ok(Value::String(s.to_string()))
}

/// Convert JSON Value to SLIM format
fn value_to_slim(v: &Value) -> String {
    match v {
        Value::Null => "!null".to_string(),
        Value::Bool(true) => "?T".to_string(),
        Value::Bool(false) => "?F".to_string(),
        Value::Number(n) => format!("#{}", n),
        Value::String(s) => {
            if s.contains(',') || s.contains(':') || s.contains(' ') {
                format!("\"{}\"", s)
            } else {
                s.clone()
            }
        }
        Value::Array(arr) => {
            let elements: Vec<String> = arr.iter().map(value_to_slim).collect();
            format!("@[{}]", elements.join(";"))
        }
        Value::Object(map) => {
            let pairs: Vec<String> = map.iter()
                .map(|(k, v)| format!("{}:{}", k, value_to_slim(v)))
                .collect();
            format!("{{{}}}", pairs.join(","))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_number() {
        assert_eq!(parse_slim_value("#42").unwrap(), Value::from(42));
        assert_eq!(parse_slim_value("#3.14").unwrap(), Value::from(3.14));
    }

    #[test]
    fn test_parse_boolean() {
        assert_eq!(parse_slim_value("?T").unwrap(), Value::Bool(true));
        assert_eq!(parse_slim_value("?F").unwrap(), Value::Bool(false));
    }

    #[test]
    fn test_parse_request() {
        let req = SlimRpcRequest::from_slim("{1.0|chain_info|{}|#1}").unwrap();
        assert_eq!(req.method, "chain_info");
        assert_eq!(req.id, Value::from(1));
    }
}
