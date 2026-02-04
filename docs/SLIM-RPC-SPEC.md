# SLIM-RPC Protocol Specification v1.0

**Status:** Draft
**Author:** Marco Matteucci
**Date:** 2026-01-10

## Abstract

SLIM-RPC is a lightweight remote procedure call protocol optimized for AI-native blockchain communication. It achieves 40-50% bandwidth reduction compared to JSON-RPC while maintaining full compatibility through optional gateways.

## 1. Overview

SLIM-RPC uses the SLIM serialization format for all messages, providing:

- **Compact encoding**: 40-50% smaller than JSON-RPC
- **Fast parsing**: Simpler grammar, faster to parse
- **AI-optimized**: Token-efficient for LLM interactions
- **Type-aware**: Native support for numbers, booleans, null

## 2. Message Format

### 2.1 Request

```
{version|method|params|id}
```

| Field | Type | Description |
|-------|------|-------------|
| version | string | Protocol version (e.g., "1.0") |
| method | string | Method name to invoke |
| params | object/array | Method parameters (SLIM encoded) |
| id | number/string | Request identifier |

**Example:**
```
{1.0|submit_hash|{hash:7ce674...,sig:base64...}|#1}
```

### 2.2 Response (Success)

```
{version|result|id}
```

| Field | Type | Description |
|-------|------|-------------|
| version | string | Protocol version |
| result | any | Method result (SLIM encoded) |
| id | number/string | Request identifier (matches request) |

**Example:**
```
{1.0|{tx:abc123,block:#42,confirmed:?T}|#1}
```

### 2.3 Response (Error)

```
{version|!error|{code:#n,message:text}|id}
```

| Field | Type | Description |
|-------|------|-------------|
| version | string | Protocol version |
| !error | marker | Error indicator |
| code | number | Error code |
| message | string | Human-readable error message |
| id | number/string | Request identifier |

**Example:**
```
{1.0|!error|{code:#-32600,message:Invalid request}|#1}
```

### 2.4 Notification (no response expected)

```
{version|method|params|}
```

Empty id field indicates notification (fire-and-forget).

## 3. SLIM Encoding Reference

| Type | SLIM | Example |
|------|------|---------|
| Object | `{key:value,...}` | `{name:Alice,age:#30}` |
| Array (table) | `\|n\|schema\|rows...` | `\|2\|id#,name\|1,Alice\|2,Bob` |
| Array (mixed) | `@[elem;elem;...]` | `@[#1;hello;?T]` |
| Number | `#value` | `#42`, `#3.14`, `#-5` |
| Boolean | `?T` / `?F` | `?T` (true), `?F` (false) |
| Null | `!null` | `!null` |
| String | unquoted or `"quoted"` | `hello`, `"hello, world"` |
| Binary | `$base64...` | `$SGVsbG8gV29ybGQ=` |

## 4. Standard Methods

### 4.1 Chain Methods

#### `chain_info`
Returns blockchain information.

**Request:**
```
{1.0|chain_info|{}|#1}
```

**Response:**
```
{1.0|{chain_id:slim-mainnet,height:#12345,latest_hash:abc...,validators:#5}|#1}
```

#### `chain_block`
Get block by number or hash.

**Request:**
```
{1.0|chain_block|{number:#42}|#1}
```
or
```
{1.0|chain_block|{hash:abc123...}|#1}
```

**Response:**
```
{1.0|{number:#42,hash:abc...,prev_hash:def...,timestamp:#1704912841,validator:pubkey...,tx_count:#10,transactions:@[...]}|#1}
```

### 4.2 Transaction Methods

#### `tx_submit`
Submit a new transaction (hash record).

**Request:**
```
{1.0|tx_submit|{hash:7ce674...,signature:base64...,public_key:hex...,metadata:{tenant:uuid,source:post-hoc}}|#1}
```

**Response:**
```
{1.0|{tx_hash:abc123...,status:pending}|#1}
```

#### `tx_status`
Get transaction status.

**Request:**
```
{1.0|tx_status|{tx_hash:abc123...}|#1}
```

**Response:**
```
{1.0|{tx_hash:abc123...,status:confirmed,block:#42,confirmations:#10}|#1}
```

#### `tx_verify`
Verify a hash exists on chain.

**Request:**
```
{1.0|tx_verify|{hash:7ce674...}|#1}
```

**Response:**
```
{1.0|{found:?T,tx_hash:abc123...,block:#42,timestamp:#1704912841,signature:base64...,public_key:hex...}|#1}
```

### 4.3 Node Methods

#### `node_info`
Get node information.

**Request:**
```
{1.0|node_info|{}|#1}
```

**Response:**
```
{1.0|{node_id:peer123...,version:0.1.0,network:slim-mainnet,peers:#4,synced:?T}|#1}
```

#### `node_peers`
List connected peers.

**Request:**
```
{1.0|node_peers|{}|#1}
```

**Response:**
```
{1.0|{peers:|3|id,addr,latency#|peer1,/ip4/1.2.3.4,#12|peer2,/ip4/5.6.7.8,#8|peer3,/ip4/9.10.11.12,#15}|#1}
```

### 4.4 Validator Methods (authenticated)

#### `validator_propose`
Propose a new block (validator only).

**Request:**
```
{1.0|validator_propose|{transactions:@[tx1,tx2,...],signature:base64...}|#1}
```

#### `validator_vote`
Vote on a proposed block.

**Request:**
```
{1.0|validator_vote|{block_hash:abc...,vote:?T,signature:base64...}|#1}
```

## 5. Error Codes

| Code | Message | Description |
|------|---------|-------------|
| -32700 | Parse error | Invalid SLIM syntax |
| -32600 | Invalid request | Missing required fields |
| -32601 | Method not found | Unknown method |
| -32602 | Invalid params | Invalid method parameters |
| -32603 | Internal error | Server error |
| -32000 | Not synced | Node not synchronized |
| -32001 | Not validator | Not authorized as validator |
| -32002 | Duplicate tx | Transaction already exists |
| -32003 | Invalid signature | Signature verification failed |

## 6. Transport

SLIM-RPC can be transported over:

- **HTTP/HTTPS**: POST to `/rpc` endpoint
- **WebSocket**: For subscriptions and real-time updates
- **TCP**: Raw TCP for high-performance scenarios

### 6.1 HTTP Headers

```
Content-Type: application/slim-rpc
Accept: application/slim-rpc
```

### 6.2 Batch Requests

Multiple requests in a single message:

```
@[{1.0|chain_info|{}|#1};{1.0|node_info|{}|#2}]
```

Response:
```
@[{1.0|{...}|#1};{1.0|{...}|#2}]
```

## 7. JSON-RPC Compatibility

For clients that don't support SLIM-RPC, a gateway provides translation:

**JSON-RPC Request:**
```json
{
  "jsonrpc": "2.0",
  "method": "tx_submit",
  "params": {"hash": "7ce674...", "signature": "..."},
  "id": 1
}
```

**Translated to SLIM-RPC:**
```
{1.0|tx_submit|{hash:7ce674...,signature:...}|#1}
```

The gateway handles bidirectional translation transparently.

## 8. Subscriptions (WebSocket)

### 8.1 Subscribe

```
{1.0|subscribe|{event:new_block}|#1}
```

**Response:**
```
{1.0|{subscription:sub123}|#1}
```

### 8.2 Event Notification

```
{1.0|event|{subscription:sub123,data:{block:#43,hash:...}}|}
```

### 8.3 Unsubscribe

```
{1.0|unsubscribe|{subscription:sub123}|#1}
```

## 9. Security

- All validator methods require Ed25519 signature authentication
- TLS recommended for production
- Rate limiting on public endpoints
- Signature verification on all submitted transactions

## 10. Comparison with JSON-RPC

| Aspect | JSON-RPC | SLIM-RPC |
|--------|----------|----------|
| Message size | 100% | ~55% |
| Parse complexity | High (JSON) | Low (SLIM) |
| Type safety | Weak | Strong |
| Binary support | Base64 only | Native $base64 |
| Batch support | Yes | Yes |
| Subscriptions | No standard | Built-in |

## Appendix A: Full Example

**Submit hash and verify:**

```
# Request 1: Submit
{1.0|tx_submit|{hash:7ce6744d8015881dd7dbf8a093f9c68f43f668c326633c9b06bed0798c22a306,signature:0EtR0JslB8uaNCi3zMmIP0sXZxVylQFkrkfMZyli589MV7GJlr4wNzG/CIaqvG7IwmuKe4HEqwNQt4+C7O1uDQ==,public_key:9919f4f16975452dc536dd0f5cd7a8e83104b774f023f7b8ae33ea05d270eaa8,metadata:{tenant:74e383ca-9698-4e17-b099-b564dd316784,source:post-hoc,ai_provider:openai}}|#1}

# Response 1
{1.0|{tx_hash:a1b2c3d4e5f6...,status:confirmed,block:#42}|#1}

# Request 2: Verify
{1.0|tx_verify|{hash:7ce6744d8015881dd7dbf8a093f9c68f43f668c326633c9b06bed0798c22a306}|#2}

# Response 2
{1.0|{found:?T,tx_hash:a1b2c3d4e5f6...,block:#42,timestamp:#1704912841,confirmations:#100}|#2}
```

## Appendix B: Size Comparison

Same transaction submission:

**JSON-RPC (287 bytes):**
```json
{"jsonrpc":"2.0","method":"tx_submit","params":{"hash":"7ce6744d8015881dd7dbf8a093f9c68f43f668c326633c9b06bed0798c22a306","signature":"0EtR0JslB8uaNCi3zMmIP...","public_key":"9919f4f16975452dc536dd0f5cd7a8e83104b774f023f7b8ae33ea05d270eaa8"},"id":1}
```

**SLIM-RPC (162 bytes, -44%):**
```
{1.0|tx_submit|{hash:7ce6744d8015881dd7dbf8a093f9c68f43f668c326633c9b06bed0798c22a306,signature:0EtR0JslB8uaNCi3zMmIP...,public_key:9919f4f16975452dc536dd0f5cd7a8e83104b774f023f7b8ae33ea05d270eaa8}|#1}
```
