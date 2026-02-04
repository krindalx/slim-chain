/**
 * SLIM-CHAIN WebSocket Client Example
 *
 * This is an example client that connects to the WS Bridge
 * to receive blocks and submit transactions.
 *
 * Usage:
 *   node client-example.js wss://slimp2p.frux.pro/p2p
 */

import WebSocket from 'ws';

const WS_URL = process.argv[2] || 'ws://localhost:9280/p2p';

console.log(`[Client] Connecting to ${WS_URL}...`);

const ws = new WebSocket(WS_URL);

let currentHeight = 0;

ws.on('open', () => {
  console.log('[Client] Connected!');

  // Subscribe to updates
  ws.send(JSON.stringify({ type: 'Subscribe' }));
});

ws.on('message', (data) => {
  try {
    const message = JSON.parse(data.toString());

    switch (message.type) {
      case 'Welcome':
        console.log(`[Client] Welcome! Bridge version: ${message.data.bridgeVersion}`);
        console.log(`[Client] Current height: ${message.data.currentHeight}`);
        currentHeight = message.data.currentHeight;
        break;

      case 'Subscribed':
        console.log(`[Client] Subscribed to updates. Height: ${message.data.currentHeight}`);
        break;

      case 'NewBlock':
        const block = message.data;
        console.log(`[Client] New block #${parseInt(block.number, 16)}`);
        console.log(`         Hash: ${block.hash?.substring(0, 18)}...`);
        console.log(`         Txs: ${block.transactions?.length || 0}`);
        break;

      case 'Pong':
        console.log(`[Client] Pong from ${message.data.nodeId} at height ${message.data.height}`);
        break;

      case 'SyncResponse':
        console.log(`[Client] Received ${message.data.blocks.length} blocks`);
        for (const block of message.data.blocks) {
          console.log(`         Block #${parseInt(block.number, 16)}: ${block.hash?.substring(0, 18)}...`);
        }
        break;

      case 'Error':
        console.error(`[Client] Error: ${message.data.message}`);
        break;

      default:
        console.log(`[Client] Received: ${message.type}`, message.data);
    }
  } catch (error) {
    console.error('[Client] Parse error:', error.message);
  }
});

ws.on('close', (code, reason) => {
  console.log(`[Client] Disconnected: ${code} - ${reason || 'no reason'}`);
  process.exit(0);
});

ws.on('error', (err) => {
  console.error(`[Client] Error: ${err.message}`);
});

// Send ping every 30s
setInterval(() => {
  if (ws.readyState === WebSocket.OPEN) {
    ws.send(JSON.stringify({ type: 'Ping' }));
  }
}, 30000);

// Handle Ctrl+C
process.on('SIGINT', () => {
  console.log('\n[Client] Closing connection...');
  ws.close();
});

// Interactive commands
process.stdin.setEncoding('utf8');
console.log('\n[Client] Commands:');
console.log('  ping     - Send ping');
console.log('  sync N   - Request sync from height N');
console.log('  quit     - Disconnect\n');

process.stdin.on('data', (input) => {
  const cmd = input.trim().toLowerCase();

  if (cmd === 'ping') {
    ws.send(JSON.stringify({ type: 'Ping' }));
  } else if (cmd.startsWith('sync')) {
    const height = parseInt(cmd.split(' ')[1]) || 0;
    console.log(`[Client] Requesting sync from height ${height}...`);
    ws.send(JSON.stringify({
      type: 'SyncRequest',
      data: { from_height: height }
    }));
  } else if (cmd === 'quit' || cmd === 'exit') {
    ws.close();
  }
});
