# SLIM-CHAIN

[![Rust CI](https://github.com/krindalx/slim-chain/workflows/Rust%20CI/badge.svg)](https://github.com/krindalx/slim-chain/actions)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)
[![Rust](https://img.shields.io/badge/rust-1.75%2B-orange.svg)](https://www.rust-lang.org/)
[![Docker](https://img.shields.io/badge/docker-ready-blue.svg)](https://www.docker.com/)
[![PRs Welcome](https://img.shields.io/badge/PRs-welcome-brightgreen.svg)](CONTRIBUTING.md)

**AI-Native Blockchain with SLIM-RPC Protocol**

SLIM-CHAIN is a high-performance blockchain designed specifically for AI transaction certification. It uses the custom SLIM-RPC protocol for 40-50% bandwidth reduction compared to JSON-RPC.

## Features

- **SLIM-RPC Protocol**: Custom RPC format with ~44% smaller messages
- **PoA Consensus**: Proof of Authority with ~1 second finality
- **Ed25519 Signatures**: Same cryptographic standard as FRUX-AUDIT
- **RocksDB Storage**: Fast, reliable persistent storage
- **Multi-Protocol RPC**: Supports both SLIM-RPC and JSON-RPC
- **Docker-Native**: Designed to run as containerized nodes

## Architecture

```
┌─────────────────────────────────────────────────────────────┐
│                     SLIM-CHAIN Network                       │
│                                                              │
│  ┌──────────┐    ┌──────────┐    ┌──────────┐               │
│  │  Node 1  │────│  Node 2  │────│  Node 3  │               │
│  │Validator │    │Validator │    │Validator │               │
│  └────┬─────┘    └────┬─────┘    └────┬─────┘               │
│       │               │               │                      │
│       └───────────────┼───────────────┘                      │
│                       │                                      │
│                       ▼                                      │
│              ┌────────────────┐                              │
│              │    Observer    │ (Read-only node)             │
│              └────────────────┘                              │
│                       │                                      │
└───────────────────────┼──────────────────────────────────────┘
                        │
                        ▼
             ┌──────────────────┐
             │   FRUX-AUDIT     │
             │  (Certification) │
             └──────────────────┘
```

## Quick Start

### With Docker Compose (Recommended)

```bash
# From TOON-HUB root directory
docker-compose -f docker-compose.slim-chain.yml up -d

# Check status
docker-compose -f docker-compose.slim-chain.yml ps

# View logs
docker-compose -f docker-compose.slim-chain.yml logs -f slim-node-1
```

### SLIM-CHAIN Only (Development)

```bash
cd SLIM-CHAIN
docker-compose up -d

# This starts:
# - 3 Validator nodes (ports 8545-8547)
# - 1 Observer node (port 8548)
# - SLIM-RPC Gateway (port 8080)
```

## RPC Endpoints

Each node exposes:

| Endpoint | Description |
|----------|-------------|
| `GET /health` | Health check |
| `GET /` | Node info |
| `POST /rpc` | RPC endpoint (SLIM-RPC or JSON-RPC) |
| `GET /chain/info` | Chain information |
| `GET /chain/block/:id` | Get block by height or hash |
| `POST /tx/submit` | Submit transaction |
| `GET /tx/:hash` | Get transaction |
| `GET /verify/:hash` | Verify data hash |

## SLIM-RPC Protocol

SLIM-RPC uses a compact format:

```
{version|method|params|id}
```

### Example Request

```
{1.0|tx_submit|{hash:abc123,signature:def456}|#1}
```

### Example Response

```
{1.0|{tx_hash:789xyz,status:pending}|#1}
```

### Value Encoding

| Type | Format | Example |
|------|--------|---------|
| Number | `#value` | `#42`, `#3.14` |
| Boolean | `?T` / `?F` | `?T` |
| Null | `!null` | `!null` |
| String | Plain or quoted | `hello`, `"has spaces"` |
| Array | `@[elem;elem]` | `@[#1;#2;#3]` |
| Object | `{key:value}` | `{name:John,age:#30}` |

### Size Comparison

| Protocol | Request Size | Response Size |
|----------|-------------|---------------|
| JSON-RPC | 287 bytes | 198 bytes |
| SLIM-RPC | 162 bytes | 112 bytes |
| **Savings** | **-44%** | **-43%** |

## JSON-RPC Methods

For compatibility, JSON-RPC is also supported:

### chain_info

```json
{
  "jsonrpc": "2.0",
  "method": "chain_info",
  "params": {},
  "id": 1
}
```

### tx_submit

```json
{
  "jsonrpc": "2.0",
  "method": "tx_submit",
  "params": {
    "data_hash": "abc123...",
    "signature": "base64...",
    "public_key": "hex..."
  },
  "id": 1
}
```

### tx_verify

```json
{
  "jsonrpc": "2.0",
  "method": "tx_verify",
  "params": {
    "hash": "abc123..."
  },
  "id": 1
}
```

## Integration with FRUX-AUDIT

FRUX-AUDIT automatically anchors certified records to SLIM-CHAIN when configured:

```bash
# Environment variables for FRUX-AUDIT
SLIM_CHAIN_NODES=http://slim-node-1:8545,http://slim-node-2:8545,http://slim-node-3:8545
SLIM_CHAIN_TIMEOUT=5000
SLIM_CHAIN_RETRIES=3
```

When ingesting with `anchorOnChain: true`:

```bash
curl -X POST https://auditapi.frux.pro/v1/ingest \
  -H "X-API-Key: your_api_key" \
  -H "Content-Type: application/json" \
  -d '{
    "data": {"prompt": "Hello", "response": "World"},
    "anchorOnChain": true
  }'
```

Response includes blockchain transaction:

```json
{
  "id": "...",
  "hash": "abc123...",
  "signature": "...",
  "onChain": true,
  "chain": "slim-chain",
  "txHash": "def456..."
}
```

## Configuration

### Environment Variables

| Variable | Description | Default |
|----------|-------------|---------|
| `CHAIN_ID` | Chain identifier | `slim-testnet` |
| `DATA_DIR` | Data storage path | `/data` |
| `RPC_PORT` | RPC server port | `8545` |
| `P2P_PORT` | P2P network port | `30303` |
| `VALIDATOR_MODE` | Enable block production | `false` |
| `VALIDATOR_KEY` | Ed25519 private key (hex) | - |
| `PEERS` | Comma-separated peer list | - |
| `BLOCK_TIME_MS` | Block interval | `1000` |
| `RUST_LOG` | Log level | `info` |

## Development

### Prerequisites

- Docker & Docker Compose
- (Optional) Rust 1.75+ for local development

### Local Build

```bash
# Build with Docker
docker build -t slim-chain .

# Run single node
docker run -p 8545:8545 -e VALIDATOR_MODE=true slim-chain
```

### Project Structure

```
SLIM-CHAIN/
├── src/
│   ├── main.rs           # Entry point
│   ├── core/             # Blockchain core
│   │   ├── types.rs      # Hash, signatures
│   │   ├── transaction.rs
│   │   ├── block.rs
│   │   └── chain.rs
│   ├── consensus/        # PoA consensus
│   │   └── poa.rs
│   ├── network/          # P2P networking
│   │   └── p2p.rs
│   ├── storage/          # RocksDB storage
│   │   └── rocks.rs
│   ├── rpc/              # HTTP RPC server
│   │   ├── server.rs
│   │   └── handlers.rs
│   └── slim_rpc/         # SLIM-RPC codec
│       └── mod.rs
├── docs/
│   └── SLIM-RPC-SPEC.md  # Protocol specification
├── Cargo.toml
├── Dockerfile
└── docker-compose.yml
```

## License

MIT License - See [LICENSE](LICENSE) for details.

## Contributing

Contributions welcome! Please read the SLIM-RPC specification before implementing protocol changes.
