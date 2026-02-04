# SLIM-CHAIN Deployment Guide

## Indice

1. [Architettura](#architettura)
2. [Endpoint API](#endpoint-api)
3. [Configurazione HTTPS con HA Proxy](#configurazione-https)
4. [Aggiungere un Nodo Remoto](#aggiungere-nodo-remoto)
5. [Sincronizzazione Blockchain](#sincronizzazione)
6. [Esempi di Chiamate API](#esempi-api)

---

## Architettura

```
                                    INTERNET
                                        │
                                        │ HTTPS (443)
                                        ▼
                              ┌─────────────────┐
                              │    HA Proxy     │
                              │ slimbc.frux.pro │
                              └────────┬────────┘
                                       │ HTTP (8545)
                                       ▼
┌──────────────────────────────────────────────────────────────────┐
│                        RETE DOCKER LOCALE                        │
│                                                                  │
│  ┌──────────┐    ┌──────────┐    ┌──────────┐    ┌──────────┐   │
│  │ Node 1   │◄──►│ Node 2   │◄──►│ Node 3   │◄──►│ Observer │   │
│  │ Validator│    │ Validator│    │ Validator│    │ Read-only│   │
│  │ :8545    │    │ :8546    │    │ :8547    │    │ :8548    │   │
│  └──────────┘    └──────────┘    └──────────┘    └──────────┘   │
│        ▲                                                ▲        │
│        │           Gossip HTTP interno                  │        │
│        └────────────────────────────────────────────────┘        │
└──────────────────────────────────────────────────────────────────┘
                                       │
                                       │ Gossip HTTP (porta 8545)
                                       ▼
                              ┌─────────────────┐
                              │  Nodo Remoto    │
                              │  (altro server) │
                              └─────────────────┘
```

### Componenti

| Componente | Porta | Ruolo |
|------------|-------|-------|
| **Validator Node** | 8545-8547 | Crea blocchi, partecipa al consenso |
| **Observer Node** | 8548 | Solo lettura, non crea blocchi |
| **HA Proxy** | 443 | Termina HTTPS, inoltra a nodo interno |

---

## Endpoint API

### Endpoint Pubblici (no API Key)

| Metodo | Endpoint | Descrizione |
|--------|----------|-------------|
| GET | `/health` | Health check del nodo |
| GET | `/chain/info` | Info blockchain (height, chain_id) |
| GET | `/verify/{hash}` | Verifica se un hash esiste sulla chain |

### Endpoint Protetti (richiedono API Key)

| Metodo | Endpoint | Descrizione |
|--------|----------|-------------|
| POST | `/tx/submit` | **Invia una transazione** |
| POST | `/rpc` | Endpoint JSON-RPC/SLIM-RPC |
| GET | `/tx/{hash}` | Recupera dettagli transazione |
| GET | `/chain/block/{id}` | Recupera blocco per height o hash |

### Endpoint Interni (solo tra nodi)

| Metodo | Endpoint | Descrizione |
|--------|----------|-------------|
| POST | `/internal/gossip` | Propagazione TX/blocchi tra nodi |
| POST | `/internal/sync` | Sincronizzazione blockchain |

---

## Configurazione HTTPS

### HA Proxy Configuration

```haproxy
# /etc/haproxy/haproxy.cfg

frontend https_frontend
    bind *:443 ssl crt /etc/haproxy/certs/slimbc.frux.pro.pem
    mode http

    # ACL per SLIM-CHAIN
    acl is_slimbc hdr(host) -i slimbc.frux.pro

    use_backend slim_chain_backend if is_slimbc

backend slim_chain_backend
    mode http
    option httpchk GET /health

    # Puoi bilanciare su più nodi o usarne uno solo
    # Per scritture, meglio un singolo nodo per evitare race condition
    server slim-node-1 127.0.0.1:8545 check

    # Oppure load balance su tutti (per letture)
    # server slim-node-1 127.0.0.1:8545 check
    # server slim-node-2 127.0.0.1:8546 check backup
    # server slim-node-3 127.0.0.1:8547 check backup
```

### Nginx Alternative

```nginx
server {
    listen 443 ssl http2;
    server_name slimbc.frux.pro;

    ssl_certificate /etc/letsencrypt/live/slimbc.frux.pro/fullchain.pem;
    ssl_certificate_key /etc/letsencrypt/live/slimbc.frux.pro/privkey.pem;

    location / {
        proxy_pass http://127.0.0.1:8545;
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
    }
}
```

---

## Aggiungere un Nodo Remoto

### Scenario: Nodo su server esterno che si connette alla rete

#### 1. Sul Server Principale (dove hai i 3 nodi)

Assicurati che almeno un nodo sia raggiungibile dall'esterno. Puoi:

**Opzione A**: Esporre un nodo direttamente (con firewall)
```bash
# Apri porta 8545 solo per l'IP del server remoto
ufw allow from <IP_SERVER_REMOTO> to any port 8545
```

**Opzione B**: Usare HA Proxy anche per i nodi interni
```haproxy
# Endpoint interno per altri nodi (no HTTPS, ma con auth)
frontend internal_nodes
    bind *:8550
    mode http
    use_backend slim_internal

backend slim_internal
    server slim-node-1 127.0.0.1:8545
```

#### 2. Sul Server Remoto

Crea un `docker-compose.yml` per il nuovo nodo:

```yaml
# docker-compose.remote-node.yml
services:
  slim-node-remote:
    image: toon-hub-slim-node-1:latest  # O rebuilda dal sorgente
    container_name: slim-node-remote
    environment:
      - RUST_LOG=info
      - NODE_ID=node-remote-1
      - DATA_DIR=/data
      - RPC_PORT=8545
      - P2P_PORT=30303
      - CHAIN_ID=slim-mainnet-1
      - BLOCK_TIME_MS=1000

      # IMPORTANTE: Punta ai nodi esistenti
      # Usa gli URL pubblici HTTPS o gli IP interni
      - PEERS=slimbc.frux.pro:443
      # Oppure con IP diretto:
      # - BOOTSTRAP_NODES=http://<IP_SERVER_PRINCIPALE>:8545

      # Se vuole essere validator (opzionale)
      # - VALIDATOR_KEY=0x...nuova_chiave...

      # Stesse credenziali della rete
      - API_KEY=slim-api-key-demo-12345
      - API_KEY_REQUIRED=true
      - NETWORK_SECRET=slim-network-secret-shared-2024
    ports:
      - "8545:8545"
      - "30303:30303"
    volumes:
      - slim-data-remote:/data
    restart: unless-stopped

volumes:
  slim-data-remote:
```

#### 3. Avvia il Nodo Remoto

```bash
docker-compose -f docker-compose.remote-node.yml up -d
```

#### 4. Verifica Connessione

```bash
# Sul nodo remoto, verifica che si sia sincronizzato
curl http://localhost:8545/chain/info

# Dovrebbe mostrare la stessa height dei nodi principali
```

---

## Sincronizzazione

### Come Funziona

Quando un nuovo nodo si connette:

1. **Connessione ai Peer**: Il nodo legge `PEERS` e si connette agli altri nodi
2. **Ping/Pong**: Scambia info sulla height corrente
3. **Sync Request**: Se la sua height è inferiore, richiede i blocchi mancanti
4. **Download Blocchi**: Riceve blocchi in batch da `/internal/sync`
5. **Validazione**: Ogni blocco viene validato prima di essere salvato
6. **Gossip**: Una volta sincronizzato, riceve nuovi blocchi via gossip

```
Nodo Nuovo (height=0)              Nodo Esistente (height=100)
       │                                      │
       │──── Ping {height: 0} ───────────────►│
       │◄─── Pong {height: 100} ──────────────│
       │                                      │
       │──── SyncRequest {from: 0} ──────────►│
       │◄─── SyncResponse {blocks: [0-99]} ───│
       │                                      │
       │──── SyncRequest {from: 100} ─────────►│
       │◄─── SyncResponse {blocks: [100]} ────│
       │                                      │
       │     [Ora sincronizzato]              │
       │                                      │
       │◄─── NewBlock {height: 101} ──────────│ (gossip)
```

### Tempi di Sync

- **Blockchain vuota**: Istantaneo
- **1000 blocchi**: ~10 secondi
- **100.000 blocchi**: ~10 minuti (dipende dalla rete)

---

## Esempi API

### Base URL

```
Produzione: https://slimbc.frux.pro
Locale:     http://localhost:8545
```

### Headers Richiesti

```
X-API-Key: slim-api-key-demo-12345
Content-Type: application/json
```

---

### 1. Verificare lo Stato della Chain

```bash
curl https://slimbc.frux.pro/chain/info
```

**Risposta:**
```json
{
  "chain_id": "slim-mainnet-1",
  "height": 1234,
  "latest_hash": "abc123..."
}
```

---

### 2. Inviare una Transazione (Ancorare un Hash)

Questo è l'endpoint principale che FRUX-AUDIT chiamerà per ancorare i certificati.

```bash
curl -X POST https://slimbc.frux.pro/tx/submit \
  -H "Content-Type: application/json" \
  -H "X-API-Key: slim-api-key-demo-12345" \
  -d '{
    "hash": "<SHA256_DEL_CERTIFICATO_IN_HEX_64_CHARS>",
    "signature": "<FIRMA_ED25519_IN_BASE64>",
    "public_key": "<CHIAVE_PUBBLICA_ED25519_IN_HEX_64_CHARS>",
    "metadata": {
      "tenant_id": "frux-tenant-123",
      "source": "frux-audit-api",
      "ai_provider": "openai",
      "model": "gpt-4"
    }
  }'
```

**Parametri:**

| Campo | Tipo | Descrizione |
|-------|------|-------------|
| `hash` | string | SHA256 del dato da ancorare (64 caratteri hex) |
| `signature` | string | Firma Ed25519 del hash (base64) |
| `public_key` | string | Chiave pubblica Ed25519 (64 caratteri hex) |
| `metadata` | object | Metadati opzionali |

**Risposta Successo:**
```json
{
  "tx_hash": "def456...",
  "status": "pending",
  "propagated": true
}
```

**Risposta Errore (no API key):**
```json
{
  "error": "Unauthorized",
  "message": "Missing API key"
}
```

---

### 3. Verificare un Hash sulla Blockchain

Endpoint pubblico per verificare se un certificato è stato ancorato.

```bash
curl https://slimbc.frux.pro/verify/abc123def456...
```

**Risposta (trovato):**
```json
{
  "found": true,
  "hash": "abc123...",
  "tx_hash": "def456...",
  "block_height": 1234,
  "timestamp": 1704067200000
}
```

**Risposta (non trovato):**
```json
{
  "found": false,
  "hash": "abc123..."
}
```

---

### 4. Recuperare Dettagli Transazione

```bash
curl https://slimbc.frux.pro/tx/def456... \
  -H "X-API-Key: slim-api-key-demo-12345"
```

**Risposta:**
```json
{
  "tx_hash": "def456...",
  "data_hash": "abc123...",
  "signature": "base64...",
  "public_key": "hex...",
  "timestamp": 1704067200000,
  "block_height": 1234,
  "metadata": {
    "tenant_id": "frux-tenant-123",
    "source": "frux-audit-api"
  }
}
```

---

### 5. Recuperare un Blocco

```bash
# Per height
curl https://slimbc.frux.pro/chain/block/1234 \
  -H "X-API-Key: slim-api-key-demo-12345"

# Per hash
curl https://slimbc.frux.pro/chain/block/abc123... \
  -H "X-API-Key: slim-api-key-demo-12345"
```

**Risposta:**
```json
{
  "block": {
    "height": 1234,
    "hash": "abc123...",
    "prev_hash": "999888...",
    "tx_root": "merkle...",
    "timestamp": 1704067200000,
    "validator": "validator_pubkey...",
    "tx_count": 5
  },
  "transactions": 5
}
```

---

### 6. JSON-RPC (Alternativo)

```bash
curl -X POST https://slimbc.frux.pro/rpc \
  -H "Content-Type: application/json" \
  -H "X-API-Key: slim-api-key-demo-12345" \
  -d '{
    "jsonrpc": "2.0",
    "method": "tx_submit",
    "params": {
      "hash": "abc123...",
      "signature": "base64...",
      "public_key": "hex..."
    },
    "id": 1
  }'
```

---

## Integrazione FRUX-AUDIT

### Esempio TypeScript

```typescript
// frux-audit/api/src/services/blockchain.ts

import axios from 'axios';
import crypto from 'crypto';
import * as ed25519 from '@noble/ed25519';

const SLIM_CHAIN_URL = process.env.SLIM_CHAIN_URL || 'https://slimbc.frux.pro';
const SLIM_CHAIN_API_KEY = process.env.SLIM_CHAIN_API_KEY || 'slim-api-key-demo-12345';

// Keypair per firmare (genera una volta e salva)
const PRIVATE_KEY = process.env.SLIM_CHAIN_PRIVATE_KEY; // hex

export async function anchorCertificate(certificateData: any): Promise<string> {
  // 1. Calcola hash del certificato
  const dataString = JSON.stringify(certificateData);
  const hash = crypto.createHash('sha256').update(dataString).digest('hex');

  // 2. Firma l'hash
  const privateKeyBytes = Buffer.from(PRIVATE_KEY, 'hex');
  const hashBytes = Buffer.from(hash, 'hex');
  const signature = await ed25519.sign(hashBytes, privateKeyBytes);
  const signatureBase64 = Buffer.from(signature).toString('base64');

  // 3. Ottieni chiave pubblica
  const publicKey = await ed25519.getPublicKey(privateKeyBytes);
  const publicKeyHex = Buffer.from(publicKey).toString('hex');

  // 4. Invia alla blockchain
  const response = await axios.post(
    `${SLIM_CHAIN_URL}/tx/submit`,
    {
      hash,
      signature: signatureBase64,
      public_key: publicKeyHex,
      metadata: {
        tenant_id: certificateData.tenantId,
        source: 'frux-audit-api',
        ai_provider: certificateData.aiProvider,
        model: certificateData.model
      }
    },
    {
      headers: {
        'Content-Type': 'application/json',
        'X-API-Key': SLIM_CHAIN_API_KEY
      }
    }
  );

  // 5. Ritorna tx_hash da salvare nel DB
  return response.data.tx_hash;
}

export async function verifyCertificate(hash: string): Promise<boolean> {
  const response = await axios.get(`${SLIM_CHAIN_URL}/verify/${hash}`);
  return response.data.found === true;
}
```

---

## Checklist Produzione

- [ ] Cambiare `API_KEY` con valore sicuro (32+ caratteri random)
- [ ] Cambiare `NETWORK_SECRET` con valore sicuro
- [ ] Generare `VALIDATOR_KEY` reali per ogni nodo
- [ ] Configurare HTTPS con certificato valido
- [ ] Configurare firewall per limitare accesso porte interne
- [ ] Impostare backup periodici dei volumi `/data`
- [ ] Monitorare endpoint `/health` con alerting
- [ ] Rate limiting su HA Proxy per protezione DDoS

---

## Troubleshooting

### Il nodo remoto non si sincronizza

1. Verifica che `PEERS` punti a un nodo raggiungibile
2. Controlla che `NETWORK_SECRET` sia identico su tutti i nodi
3. Verifica firewall/porte aperte
4. Controlla logs: `docker logs slim-node-remote`

### Errore "Unauthorized"

- Verifica header `X-API-Key`
- Controlla che `API_KEY` sia configurato sul nodo

### Transazione rifiutata

- La firma deve essere valida Ed25519
- L'hash deve essere esattamente 32 bytes (64 caratteri hex)
- La chiave pubblica deve corrispondere alla firma
