# SLIM-CHAIN Light Node

Un nodo leggero che si connette alla mainnet SLIM-CHAIN via WebSocket.

## Quick Start

```bash
docker run -d -p 8545:8545 --name slim-node slimchain/light-node
```

Fatto! Il nodo si connetterà automaticamente e inizierà a sincronizzarsi.

## Verifica

```bash
# Status del nodo
curl http://localhost:8545/

# Health check
curl http://localhost:8545/health

# Block number corrente
curl -X POST -H "Content-Type: application/json" \
  -d '{"jsonrpc":"2.0","method":"eth_blockNumber","params":[],"id":1}' \
  http://localhost:8545/
```

## Configurazione

| Variabile | Default | Descrizione |
|-----------|---------|-------------|
| `BRIDGE_URL` | `wss://slimp2p.frux.pro/p2p` | URL del bridge WebSocket |
| `RPC_PORT` | `8545` | Porta per JSON-RPC |
| `DATA_DIR` | `/data` | Directory per il database locale |

## Persistenza dei dati

Per mantenere i blocchi sincronizzati tra restart:

```bash
docker run -d -p 8545:8545 -v slim-data:/data --name slim-node slimchain/light-node
```

## Metodi RPC supportati

- `eth_blockNumber` / `slim_blockNumber` - Ultimo blocco sincronizzato
- `eth_getBlockByNumber` / `slim_getBlockByNumber` - Dettagli blocco
- `eth_syncing` / `slim_syncing` - Stato sincronizzazione
- `eth_chainId` / `slim_chainId` - ID della chain
- `net_version` - Versione network
- `web3_clientVersion` - Versione client
- `slim_nodeInfo` - Info sul nodo

## Build locale

```bash
docker build -t slim-light-node .
docker run -d -p 8545:8545 slim-light-node
```
