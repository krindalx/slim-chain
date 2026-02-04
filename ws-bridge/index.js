/**
 * SLIM-CHAIN WebSocket P2P Bridge
 *
 * Bridges WebSocket connections to HTTP-based gossip protocol.
 * Allows nodes behind firewalls to participate in the network via WSS.
 *
 * Flow:
 *   External Node --WSS--> This Bridge --HTTP--> Internal SLIM Node (gossip endpoint)
 *
 * The bridge:
 * 1. Accepts WebSocket connections from external nodes
 * 2. Forwards gossip messages to internal node via HTTP
 * 3. Pushes new blocks/txs to connected WebSocket clients
 */

import { WebSocketServer } from 'ws';
import http from 'http';

const WS_PORT = parseInt(process.env.WS_PORT || '8080', 10);
const TARGET_NODE = process.env.TARGET_NODE || 'http://slim-node-1:8545';
const FRUX_API = process.env.FRUX_API || 'http://frux-audit-api:3000';
const ADMIN_KEY = process.env.ADMIN_KEY || 'frux_admin_key';
const GOSSIP_PATH = '/internal/gossip';
const HEALTH_PATH = process.env.HEALTH_PATH || '/health';
const POLL_INTERVAL = parseInt(process.env.POLL_INTERVAL || '2000', 10);

// Track state
let activeConnections = 0;
let totalConnections = 0;
let lastKnownHeight = 0;
const connectedClients = new Set();

// Create HTTP server for health checks
const server = http.createServer((req, res) => {
  if (req.url === HEALTH_PATH) {
    res.writeHead(200, { 'Content-Type': 'application/json' });
    res.end(JSON.stringify({
      status: 'ok',
      activeConnections,
      totalConnections,
      lastKnownHeight,
      targetNode: TARGET_NODE,
      uptime: process.uptime()
    }));
  } else if (req.url === '/') {
    res.writeHead(200, { 'Content-Type': 'application/json' });
    res.end(JSON.stringify({
      name: 'SLIM-CHAIN WS P2P Bridge',
      version: '1.0.0',
      description: 'WebSocket bridge for HTTP-based gossip protocol',
      endpoints: {
        websocket: `wss://host/p2p`,
        health: HEALTH_PATH
      },
      protocol: {
        connect: 'Connect via WebSocket to /p2p endpoint',
        messages: [
          'Send: { "type": "Subscribe" } - Subscribe to blocks/txs',
          'Send: { "type": "NewTransaction", "data": {...} } - Submit transaction',
          'Send: { "type": "SyncRequest", "data": { "from_height": N } } - Request sync',
          'Recv: { "type": "NewBlock", "data": {...} } - New block notification',
          'Recv: { "type": "NewTransaction", "data": {...} } - New tx notification',
        ]
      }
    }));
  } else {
    res.writeHead(404);
    res.end('Not Found');
  }
});

// Create WebSocket server
const wss = new WebSocketServer({
  server,
  path: '/p2p'
});

console.log(`[Bridge] Starting SLIM-CHAIN WS P2P Bridge`);
console.log(`[Bridge] WebSocket endpoint: ws://0.0.0.0:${WS_PORT}/p2p`);
console.log(`[Bridge] Target node: ${TARGET_NODE}`);
console.log(`[Bridge] FRUX API: ${FRUX_API}`);

/**
 * Forward a gossip message to the internal node
 */
async function forwardToNode(message) {
  try {
    const response = await fetch(`${TARGET_NODE}${GOSSIP_PATH}`, {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
        'X-Node-ID': 'ws-bridge',
      },
      body: JSON.stringify(message),
    });

    if (!response.ok) {
      throw new Error(`HTTP ${response.status}`);
    }

    return await response.json();
  } catch (error) {
    console.error(`[Bridge] Forward error: ${error.message}`);
    throw error;
  }
}

/**
 * Get current node status (height) via FRUX-AUDIT API
 */
async function getNodeStatus() {
  try {
    const response = await fetch(`${FRUX_API}/admin/health/nodes`, {
      headers: {
        'X-Admin-Key': ADMIN_KEY,
      },
    });

    if (response.ok) {
      const data = await response.json();
      // Get max height from all nodes
      if (data.nodes && data.nodes.length > 0) {
        const maxHeight = Math.max(...data.nodes.map(n => n.height || 0));
        return maxHeight;
      }
    }
  } catch (error) {
    console.error(`[Bridge] Status fetch error: ${error.message}`);
  }
  return lastKnownHeight;
}

/**
 * Get block info (simplified - just height notification)
 */
async function getBlock(height) {
  // Return simplified block info since we don't have direct block access
  // In production, this would call a proper block retrieval API
  return {
    number: height,
    timestamp: Date.now(),
  };
}

/**
 * Broadcast message to all connected WebSocket clients
 */
function broadcastToClients(message) {
  const data = JSON.stringify(message);
  for (const client of connectedClients) {
    if (client.readyState === client.OPEN) {
      client.send(data);
    }
  }
}

/**
 * Poll for new blocks and broadcast to clients
 */
async function pollForNewBlocks() {
  try {
    const currentHeight = await getNodeStatus();

    if (currentHeight > lastKnownHeight) {
      console.log(`[Bridge] New blocks detected: ${lastKnownHeight} -> ${currentHeight}`);

      // Broadcast new blocks to clients
      for (let h = lastKnownHeight + 1; h <= currentHeight; h++) {
        const block = await getBlock(h);
        if (block) {
          broadcastToClients({
            type: 'NewBlock',
            data: block,
          });
        }
      }

      lastKnownHeight = currentHeight;
    }
  } catch (error) {
    // Ignore polling errors
  }
}

// WebSocket connection handler
wss.on('connection', (ws, req) => {
  const clientIP = req.headers['x-forwarded-for'] || req.socket.remoteAddress || 'unknown';
  const connectionId = ++totalConnections;
  activeConnections++;
  connectedClients.add(ws);

  console.log(`[Bridge] [${connectionId}] New connection from ${clientIP}`);
  console.log(`[Bridge] [${connectionId}] Active connections: ${activeConnections}`);

  // Send welcome message with current state
  ws.send(JSON.stringify({
    type: 'Welcome',
    data: {
      bridgeVersion: '1.0.0',
      currentHeight: lastKnownHeight,
      nodeId: 'ws-bridge',
    },
  }));

  // Handle incoming messages
  ws.on('message', async (data) => {
    try {
      const message = JSON.parse(data.toString());
      console.log(`[Bridge] [${connectionId}] Received: ${message.type}`);

      switch (message.type) {
        case 'Subscribe':
          // Client wants to subscribe to updates (already connected, so just ack)
          ws.send(JSON.stringify({
            type: 'Subscribed',
            data: { currentHeight: lastKnownHeight },
          }));
          break;

        case 'NewTransaction':
          // Forward transaction to node
          try {
            const result = await forwardToNode(message);
            ws.send(JSON.stringify({
              type: 'TransactionResult',
              data: result,
            }));
          } catch (error) {
            ws.send(JSON.stringify({
              type: 'Error',
              data: { message: error.message },
            }));
          }
          break;

        case 'SyncRequest':
          // Handle sync request
          const fromHeight = message.data?.from_height || 0;
          const blocks = [];
          const toHeight = Math.min(fromHeight + 100, lastKnownHeight); // Max 100 blocks

          for (let h = fromHeight; h <= toHeight; h++) {
            const block = await getBlock(h);
            if (block) {
              blocks.push(block);
            }
          }

          ws.send(JSON.stringify({
            type: 'SyncResponse',
            data: { blocks },
          }));
          break;

        case 'Ping':
          ws.send(JSON.stringify({
            type: 'Pong',
            data: {
              nodeId: 'ws-bridge',
              height: lastKnownHeight,
              timestamp: Date.now(),
            },
          }));
          break;

        default:
          // Forward unknown messages to node
          try {
            const result = await forwardToNode(message);
            ws.send(JSON.stringify({
              type: 'Result',
              data: result,
            }));
          } catch (error) {
            ws.send(JSON.stringify({
              type: 'Error',
              data: { message: `Unknown message type: ${message.type}` },
            }));
          }
      }
    } catch (error) {
      console.error(`[Bridge] [${connectionId}] Message error: ${error.message}`);
      ws.send(JSON.stringify({
        type: 'Error',
        data: { message: 'Invalid message format' },
      }));
    }
  });

  ws.on('close', (code, reason) => {
    activeConnections--;
    connectedClients.delete(ws);
    console.log(`[Bridge] [${connectionId}] Disconnected: ${code}`);
    console.log(`[Bridge] [${connectionId}] Active connections: ${activeConnections}`);
  });

  ws.on('error', (err) => {
    console.error(`[Bridge] [${connectionId}] Error: ${err.message}`);
    connectedClients.delete(ws);
  });

  // Keep-alive ping
  const pingInterval = setInterval(() => {
    if (ws.readyState === ws.OPEN) {
      ws.ping();
    } else {
      clearInterval(pingInterval);
    }
  }, 30000);

  ws.on('close', () => clearInterval(pingInterval));
});

// Start polling for new blocks
setInterval(pollForNewBlocks, POLL_INTERVAL);

// Initial status fetch
getNodeStatus().then(height => {
  lastKnownHeight = height;
  console.log(`[Bridge] Initial height: ${height}`);
});

// Start server
server.listen(WS_PORT, '0.0.0.0', () => {
  console.log(`[Bridge] Server listening on port ${WS_PORT}`);
});

// Graceful shutdown
process.on('SIGTERM', () => {
  console.log('[Bridge] Shutting down...');
  for (const client of connectedClients) {
    client.close(1001, 'Server shutting down');
  }
  server.close(() => process.exit(0));
});

process.on('SIGINT', () => {
  console.log('[Bridge] Shutting down...');
  process.exit(0);
});
