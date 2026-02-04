/**
 * SLIM-CHAIN Light Node
 *
 * A lightweight node that connects to SLIM-CHAIN mainnet via WebSocket bridge.
 * Syncs blocks and exposes a local JSON-RPC endpoint.
 *
 * Usage:
 *   docker run -d -p 8545:8545 slimchain/light-node
 *
 * Or with custom bridge:
 *   docker run -d -p 8545:8545 -e BRIDGE_URL=wss://your-bridge/p2p slimchain/light-node
 */

import WebSocket from 'ws';
import http from 'http';
import Database from 'better-sqlite3';
import { existsSync, mkdirSync } from 'fs';

// Configuration
const BRIDGE_URL = process.env.BRIDGE_URL || 'wss://slimp2p.frux.pro/p2p';
const RPC_PORT = parseInt(process.env.RPC_PORT || '8545', 10);
const DATA_DIR = process.env.DATA_DIR || '/data';
const RECONNECT_DELAY = parseInt(process.env.RECONNECT_DELAY || '5000', 10);
const NODE_ID = process.env.NODE_ID || `light-${Math.random().toString(36).substring(7)}`;

// Ensure data directory exists
if (!existsSync(DATA_DIR)) {
  mkdirSync(DATA_DIR, { recursive: true });
}

// Initialize SQLite database for block storage
const db = new Database(`${DATA_DIR}/blocks.db`);
db.exec(`
  CREATE TABLE IF NOT EXISTS blocks (
    height INTEGER PRIMARY KEY,
    hash TEXT,
    timestamp INTEGER,
    data TEXT
  );
  CREATE TABLE IF NOT EXISTS sync_state (
    key TEXT PRIMARY KEY,
    value TEXT
  );
`);

// State
let ws = null;
let connected = false;
let currentHeight = 0;
let bridgeHeight = 0;
let syncing = false;

// Get last synced height from DB
const getLastHeight = db.prepare('SELECT MAX(height) as height FROM blocks');
const saveBlock = db.prepare('INSERT OR REPLACE INTO blocks (height, hash, timestamp, data) VALUES (?, ?, ?, ?)');
const getBlock = db.prepare('SELECT * FROM blocks WHERE height = ?');
const getBlockByHash = db.prepare('SELECT * FROM blocks WHERE hash = ?');

// Initialize height from DB
const lastRow = getLastHeight.get();
currentHeight = lastRow?.height || 0;

console.log(`
╔════════════════════════════════════════════════════════════╗
║           SLIM-CHAIN Light Node v1.0.0                    ║
╠════════════════════════════════════════════════════════════╣
║  Node ID:     ${NODE_ID.padEnd(42)}║
║  Bridge:      ${BRIDGE_URL.padEnd(42)}║
║  RPC Port:    ${String(RPC_PORT).padEnd(42)}║
║  Data Dir:    ${DATA_DIR.padEnd(42)}║
║  Last Height: ${String(currentHeight).padEnd(42)}║
╚════════════════════════════════════════════════════════════╝
`);

/**
 * Connect to the WebSocket bridge
 */
function connectToBridge() {
  console.log(`[Node] Connecting to bridge: ${BRIDGE_URL}`);

  ws = new WebSocket(BRIDGE_URL);

  ws.on('open', () => {
    connected = true;
    console.log('[Node] Connected to bridge');

    // Subscribe to updates
    ws.send(JSON.stringify({ type: 'Subscribe' }));

    // Request sync if we're behind
    if (currentHeight < bridgeHeight) {
      requestSync(currentHeight);
    }
  });

  ws.on('message', (data) => {
    try {
      const message = JSON.parse(data.toString());
      handleMessage(message);
    } catch (error) {
      console.error('[Node] Parse error:', error.message);
    }
  });

  ws.on('close', (code, reason) => {
    connected = false;
    console.log(`[Node] Disconnected: ${code} - ${reason || 'no reason'}`);
    scheduleReconnect();
  });

  ws.on('error', (error) => {
    console.error(`[Node] WebSocket error: ${error.message}`);
  });
}

/**
 * Handle incoming messages from bridge
 */
function handleMessage(message) {
  switch (message.type) {
    case 'Welcome':
      console.log(`[Node] Bridge version: ${message.data.bridgeVersion}`);
      bridgeHeight = message.data.currentHeight;
      console.log(`[Node] Bridge height: ${bridgeHeight}, Local height: ${currentHeight}`);

      if (currentHeight < bridgeHeight) {
        console.log(`[Node] Need to sync ${bridgeHeight - currentHeight} blocks`);
        requestSync(currentHeight);
      }
      break;

    case 'Subscribed':
      bridgeHeight = message.data.currentHeight;
      console.log(`[Node] Subscribed. Current height: ${bridgeHeight}`);
      break;

    case 'NewBlock':
      const block = message.data;
      const height = typeof block.number === 'string'
        ? parseInt(block.number, 16)
        : block.number;

      if (height > currentHeight) {
        saveBlockToDb(height, block);
        currentHeight = height;
        console.log(`[Node] New block #${height}`);
      }
      break;

    case 'SyncResponse':
      const blocks = message.data.blocks || [];
      console.log(`[Node] Received ${blocks.length} blocks for sync`);

      for (const block of blocks) {
        const h = typeof block.number === 'string'
          ? parseInt(block.number, 16)
          : block.number;
        saveBlockToDb(h, block);
        if (h > currentHeight) currentHeight = h;
      }

      syncing = false;

      // Continue syncing if still behind
      if (currentHeight < bridgeHeight) {
        setTimeout(() => requestSync(currentHeight), 100);
      } else {
        console.log(`[Node] Sync complete. Height: ${currentHeight}`);
      }
      break;

    case 'Pong':
      bridgeHeight = message.data.height;
      break;

    case 'Error':
      console.error(`[Node] Bridge error: ${message.data.message}`);
      break;

    default:
      // Ignore unknown messages
  }
}

/**
 * Save block to database
 */
function saveBlockToDb(height, block) {
  const hash = block.hash || `0x${height.toString(16).padStart(64, '0')}`;
  const timestamp = block.timestamp || Date.now();
  saveBlock.run(height, hash, timestamp, JSON.stringify(block));
}

/**
 * Request sync from a specific height
 */
function requestSync(fromHeight) {
  if (syncing || !connected) return;

  syncing = true;
  console.log(`[Node] Requesting sync from height ${fromHeight}`);

  ws.send(JSON.stringify({
    type: 'SyncRequest',
    data: { from_height: fromHeight }
  }));
}

/**
 * Schedule reconnection
 */
function scheduleReconnect() {
  console.log(`[Node] Reconnecting in ${RECONNECT_DELAY}ms...`);
  setTimeout(connectToBridge, RECONNECT_DELAY);
}

/**
 * JSON-RPC server for local queries
 */
const rpcServer = http.createServer((req, res) => {
  // CORS headers
  res.setHeader('Access-Control-Allow-Origin', '*');
  res.setHeader('Access-Control-Allow-Methods', 'POST, OPTIONS');
  res.setHeader('Access-Control-Allow-Headers', 'Content-Type');

  if (req.method === 'OPTIONS') {
    res.writeHead(204);
    res.end();
    return;
  }

  if (req.method === 'GET' && req.url === '/') {
    res.writeHead(200, { 'Content-Type': 'application/json' });
    res.end(JSON.stringify({
      name: 'SLIM-CHAIN Light Node',
      version: '1.0.0',
      nodeId: NODE_ID,
      connected,
      currentHeight,
      bridgeHeight,
      syncing,
      bridge: BRIDGE_URL,
    }));
    return;
  }

  if (req.method === 'GET' && req.url === '/health') {
    res.writeHead(200, { 'Content-Type': 'application/json' });
    res.end(JSON.stringify({
      status: connected ? 'ok' : 'disconnected',
      height: currentHeight,
      syncing,
    }));
    return;
  }

  if (req.method !== 'POST') {
    res.writeHead(405);
    res.end('Method Not Allowed');
    return;
  }

  let body = '';
  req.on('data', chunk => body += chunk);
  req.on('end', () => {
    try {
      const request = JSON.parse(body);
      const response = handleRpcRequest(request);
      res.writeHead(200, { 'Content-Type': 'application/json' });
      res.end(JSON.stringify(response));
    } catch (error) {
      res.writeHead(400, { 'Content-Type': 'application/json' });
      res.end(JSON.stringify({
        jsonrpc: '2.0',
        error: { code: -32700, message: 'Parse error' },
        id: null,
      }));
    }
  });
});

/**
 * Handle JSON-RPC requests
 */
function handleRpcRequest(request) {
  const { method, params, id } = request;

  switch (method) {
    case 'eth_blockNumber':
    case 'slim_blockNumber':
      return {
        jsonrpc: '2.0',
        result: `0x${currentHeight.toString(16)}`,
        id,
      };

    case 'eth_getBlockByNumber':
    case 'slim_getBlockByNumber':
      const blockNum = params[0] === 'latest'
        ? currentHeight
        : parseInt(params[0], 16);
      const blockData = getBlock.get(blockNum);
      return {
        jsonrpc: '2.0',
        result: blockData ? JSON.parse(blockData.data) : null,
        id,
      };

    case 'eth_syncing':
    case 'slim_syncing':
      if (!syncing && currentHeight >= bridgeHeight) {
        return { jsonrpc: '2.0', result: false, id };
      }
      return {
        jsonrpc: '2.0',
        result: {
          startingBlock: `0x0`,
          currentBlock: `0x${currentHeight.toString(16)}`,
          highestBlock: `0x${bridgeHeight.toString(16)}`,
        },
        id,
      };

    case 'net_version':
      return { jsonrpc: '2.0', result: '1', id };

    case 'eth_chainId':
    case 'slim_chainId':
      return { jsonrpc: '2.0', result: '0x534c494d', id }; // "SLIM" in hex

    case 'web3_clientVersion':
      return { jsonrpc: '2.0', result: `SLIM-LightNode/1.0.0/${NODE_ID}`, id };

    case 'slim_nodeInfo':
      return {
        jsonrpc: '2.0',
        result: {
          nodeId: NODE_ID,
          type: 'light',
          connected,
          bridge: BRIDGE_URL,
          height: currentHeight,
          syncing,
        },
        id,
      };

    default:
      return {
        jsonrpc: '2.0',
        error: { code: -32601, message: `Method not found: ${method}` },
        id,
      };
  }
}

// Start RPC server
rpcServer.listen(RPC_PORT, '0.0.0.0', () => {
  console.log(`[Node] RPC server listening on port ${RPC_PORT}`);
});

// Connect to bridge
connectToBridge();

// Keep-alive ping every 30s
setInterval(() => {
  if (connected && ws.readyState === WebSocket.OPEN) {
    ws.send(JSON.stringify({ type: 'Ping' }));
  }
}, 30000);

// Graceful shutdown
process.on('SIGTERM', () => {
  console.log('[Node] Shutting down...');
  if (ws) ws.close();
  db.close();
  rpcServer.close(() => process.exit(0));
});

process.on('SIGINT', () => {
  console.log('[Node] Shutting down...');
  if (ws) ws.close();
  db.close();
  process.exit(0);
});
