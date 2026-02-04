#!/bin/bash
# SLIM-CHAIN Demo Script
# Demonstrates the blockchain network with FRUX-AUDIT integration

set -e

echo "╔═══════════════════════════════════════════════════════════╗"
echo "║           SLIM-CHAIN Multi-Node Demo                      ║"
echo "║        AI-Native Blockchain with SLIM-RPC Protocol        ║"
echo "╚═══════════════════════════════════════════════════════════╝"
echo ""

# Colors
GREEN='\033[0;32m'
BLUE='\033[0;34m'
YELLOW='\033[1;33m'
NC='\033[0m' # No Color

# Navigate to project root
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$SCRIPT_DIR")"
TOON_HUB_ROOT="$(dirname "$PROJECT_ROOT")"

cd "$TOON_HUB_ROOT"

echo -e "${BLUE}Starting SLIM-CHAIN network...${NC}"
echo ""

# Start the network
docker-compose -f docker-compose.slim-chain.yml up -d

echo ""
echo -e "${GREEN}Waiting for nodes to initialize...${NC}"
sleep 10

# Check health
echo ""
echo -e "${BLUE}Checking node health...${NC}"
echo ""

for port in 8545 8546 8547 8548; do
    if curl -s "http://localhost:$port/health" | grep -q "ok"; then
        echo -e "  ${GREEN}✓${NC} Node on port $port is healthy"
    else
        echo -e "  ${YELLOW}⚠${NC} Node on port $port is not responding yet"
    fi
done

# Get chain info
echo ""
echo -e "${BLUE}Chain Information:${NC}"
curl -s http://localhost:8545/chain/info | jq .

# Demo: Submit a transaction via JSON-RPC
echo ""
echo -e "${BLUE}Submitting test transaction via JSON-RPC...${NC}"

RESPONSE=$(curl -s -X POST http://localhost:8545/rpc \
    -H "Content-Type: application/json" \
    -d '{
        "jsonrpc": "2.0",
        "method": "chain_info",
        "params": {},
        "id": 1
    }')

echo "$RESPONSE" | jq .

# Demo: SLIM-RPC request
echo ""
echo -e "${BLUE}Testing SLIM-RPC protocol...${NC}"
echo "Request: {1.0|chain_info|{}|#1}"

SLIM_RESPONSE=$(curl -s -X POST http://localhost:8545/rpc \
    -H "Content-Type: application/slim-rpc" \
    -d '{1.0|chain_info|{}|#1}')

echo "Response: $SLIM_RESPONSE"

# Show endpoints
echo ""
echo "═══════════════════════════════════════════════════════════"
echo ""
echo -e "${GREEN}Network is running!${NC}"
echo ""
echo "Endpoints:"
echo "  • Node 1 (Validator): http://localhost:8545"
echo "  • Node 2 (Validator): http://localhost:8546"
echo "  • Node 3 (Validator): http://localhost:8547"
echo "  • Observer Node:      http://localhost:8548"
echo ""
echo "FRUX-AUDIT API:         http://localhost:3100"
echo ""
echo "Commands:"
echo "  • Stop:  docker-compose -f docker-compose.slim-chain.yml down"
echo "  • Logs:  docker-compose -f docker-compose.slim-chain.yml logs -f"
echo "  • Scale: docker-compose -f docker-compose.slim-chain.yml up --scale slim-observer=3"
echo ""
echo "═══════════════════════════════════════════════════════════"
