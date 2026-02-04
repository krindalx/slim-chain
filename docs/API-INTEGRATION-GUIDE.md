# SLIM-CHAIN API Integration Guide

**Per il team FRUX - Guida pratica all'integrazione**

## Panoramica

SLIM-CHAIN è una blockchain per la certificazione di dati. Permette di:
- Sottomettere hash firmati (qualsiasi dato ridotto a hash)
- Verificare l'esistenza e l'integrità di hash registrati
- Ottenere prova immutabile con timestamp

## Endpoint

| Ambiente | URL | Uso |
|----------|-----|-----|
| **Produzione** | `https://slimbc.frux.pro` | Endpoint pubblico |
| Docker interno | `http://slim-node-1:8545` | Per servizi nella stessa rete Docker |
| Sviluppo locale | `http://localhost:8545` | Nodo 1 locale |
| Sviluppo locale | `http://localhost:8546` | Nodo 2 locale |
| Sviluppo locale | `http://localhost:8547` | Nodo 3 locale |
| Sviluppo locale | `http://localhost:8548` | Observer locale |

> **Nota**: Per la maggior parte dei casi d'uso, usa **FRUX-AUDIT API** (`https://auditapi.frux.pro`) che semplifica l'integrazione gestendo hash, firma e blockchain automaticamente. Vedi [FRUX-AUDIT Integration Guide](../../FRUX-AUDIT/docs/API-INTEGRATION-GUIDE.md).

## Autenticazione

Tutte le richieste protette richiedono header `X-API-Key`:

```
X-API-Key: slimbc_uj7-BQeJD0qAmWNfHF8YozpFuR2Exfb3HKUasJ9q41I
```

---

## 1. Sottomettere una Transazione

### Endpoint
```
POST /tx/submit
```

### Headers
```
Content-Type: application/json
X-API-Key: <api_key>
```

### Request Body
```json
{
  "data_hash": "7ce6744d8015881dd7dbf8a093f9c68f43f668c326633c9b06bed0798c22a306",
  "signature": "0EtR0JslB8uaNCi3zMmIP0sXZxVylQFkrkfMZyli589MV7GJlr4wNzG/CIaqvG7IwmuKe4HEqwNQt4+C7O1uDQ==",
  "public_key": "9919f4f16975452dc536dd0f5cd7a8e83104b774f023f7b8ae33ea05d270eaa8",
  "metadata": {
    "source": "post-hoc",
    "ai_provider": "openai",
    "model": "gpt-4",
    "tenant_id": "74e383ca-9698-4e17-b099-b564dd316784"
  }
}
```

### Campi

| Campo | Tipo | Obbligatorio | Descrizione |
|-------|------|--------------|-------------|
| `data_hash` | string | Sì | Hash SHA-256 del dato da certificare (64 caratteri hex) |
| `signature` | string | Sì | Firma Ed25519 dell'hash (Base64) |
| `public_key` | string | Sì | Chiave pubblica Ed25519 del firmatario (64 caratteri hex) |
| `metadata` | object | No | Metadati opzionali |
| `metadata.source` | string | No | Origine: `"post-hoc"` o `"proxy"` |
| `metadata.ai_provider` | string | No | Provider AI (es. `"openai"`, `"anthropic"`) |
| `metadata.model` | string | No | Modello AI (es. `"gpt-4"`, `"claude-3"`) |
| `metadata.tenant_id` | string | No | ID tenant |

### Response (Success)
```json
{
  "tx_hash": "970b93eafc09d095f168e2d41e26201497d6bfeea97ebcb37d7d5dc3e16f0685",
  "status": "pending",
  "propagated": true
}
```

### Response Fields

| Campo | Tipo | Descrizione |
|-------|------|-------------|
| `tx_hash` | string | Hash della transazione sulla blockchain (64 caratteri hex) |
| `status` | string | `"pending"` (in attesa di conferma) o `"confirmed"` |
| `propagated` | boolean | Se la TX è stata propagata agli altri nodi |

### Esempio cURL
```bash
curl -X POST https://slimbc.frux.pro/tx/submit \
  -H "Content-Type: application/json" \
  -H "X-API-Key: slimbc_uj7-BQeJD0qAmWNfHF8YozpFuR2Exfb3HKUasJ9q41I" \
  -d '{
    "data_hash": "7ce6744d8015881dd7dbf8a093f9c68f43f668c326633c9b06bed0798c22a306",
    "signature": "0EtR0JslB8uaNCi3zMmIP0sXZxVylQFkrkfMZyli589MV7GJlr4wNzG/CIaqvG7IwmuKe4HEqwNQt4+C7O1uDQ==",
    "public_key": "9919f4f16975452dc536dd0f5cd7a8e83104b774f023f7b8ae33ea05d270eaa8"
  }'
```

---

## 2. Recuperare una Transazione

### Endpoint
```
GET /tx/:tx_hash
```

### Esempio
```
GET /tx/970b93eafc09d095f168e2d41e26201497d6bfeea97ebcb37d7d5dc3e16f0685
```

### Response
```json
{
  "tx_hash": "970b93eafc09d095f168e2d41e26201497d6bfeea97ebcb37d7d5dc3e16f0685",
  "data_hash": "3585afc98a20b8db1d7e9b34883c7b33b151b700e051270d87e19ed6a8428303",
  "signature": "oQx2KIGvLN7/mrtoieyALKDA1u3ktV4GucRAqR+sZzyd9rRFPr8LdIg8R/YKxcOculmubCw5qtdsBZlL+czxAQ==",
  "public_key": "9919f4f16975452dc536dd0f5cd7a8e83104b774f023f7b8ae33ea05d270eaa8",
  "timestamp": 1768088507791,
  "block_height": 1962,
  "metadata": {
    "source": "post-hoc",
    "ai_provider": null,
    "model": null,
    "tenant_id": null
  }
}
```

### Esempio cURL
```bash
curl https://slimbc.frux.pro/tx/970b93eafc09d095f168e2d41e26201497d6bfeea97ebcb37d7d5dc3e16f0685 \
  -H "X-API-Key: slimbc_uj7-BQeJD0qAmWNfHF8YozpFuR2Exfb3HKUasJ9q41I"
```

---

## 3. Verificare un Hash (Endpoint Pubblico)

Questo endpoint **NON richiede autenticazione** - è pubblico per permettere a chiunque di verificare.

### Endpoint
```
GET /verify/:data_hash
```

### Esempio
```
GET /verify/3585afc98a20b8db1d7e9b34883c7b33b151b700e051270d87e19ed6a8428303
```

### Response (Hash Trovato)
```json
{
  "found": true,
  "tx_hash": "970b93eafc09d095f168e2d41e26201497d6bfeea97ebcb37d7d5dc3e16f0685",
  "block_height": 1962,
  "timestamp": 1768088507791,
  "signature": "oQx2KIGvLN7/mrtoieyALKDA1u3ktV4GucRAqR+sZzyd9rRFPr8LdIg8R/YKxcOculmubCw5qtdsBZlL+czxAQ==",
  "public_key": "9919f4f16975452dc536dd0f5cd7a8e83104b774f023f7b8ae33ea05d270eaa8"
}
```

### Response (Hash Non Trovato)
```json
{
  "found": false,
  "hash": "abc123..."
}
```

### Esempio cURL
```bash
# Nessuna API key necessaria!
curl https://slimbc.frux.pro/verify/3585afc98a20b8db1d7e9b34883c7b33b151b700e051270d87e19ed6a8428303
```

---

## 4. Informazioni sulla Chain

### Endpoint
```
GET /chain/info
```

### Response
```json
{
  "chain_id": "slim-mainnet-1",
  "height": 1962,
  "latest_hash": "f832a0e2334cc9131917bc83804a37cac0c2d496585bbb68da3ba669e17793eb"
}
```

### Esempio cURL
```bash
curl https://slimbc.frux.pro/chain/info
```

---

## 5. Ottenere un Blocco

### Endpoint
```
GET /chain/block/:id
```

Dove `:id` può essere:
- Un numero (height): `https://slimbc.frux.pro/chain/block/1962`
- Un hash: `https://slimbc.frux.pro/chain/block/f832a0e2334cc9131917bc83804a37cac0c2d496585bbb68da3ba669e17793eb`

### Response
```json
{
  "block": {
    "height": 1962,
    "hash": "f832a0e2334cc9131917bc83804a37cac0c2d496585bbb68da3ba669e17793eb",
    "prev_hash": "a1b2c3...",
    "timestamp": 1768088507000,
    "validator": "9919f4f16975452dc536dd0f5cd7a8e83104b774f023f7b8ae33ea05d270eaa8"
  },
  "transactions": 1
}
```

---

## 6. JSON-RPC (Alternativo)

Per chi preferisce JSON-RPC standard:

### Endpoint
```
POST /rpc
Content-Type: application/json
```

### tx_submit
```json
{
  "jsonrpc": "2.0",
  "method": "tx_submit",
  "params": {
    "data_hash": "7ce6744d8015881dd7dbf8a093f9c68f43f668c326633c9b06bed0798c22a306",
    "signature": "0EtR0JslB8uaNCi3zMmIP0sXZxVylQFkrkfMZyli589MV7GJlr4wNzG/CIaqvG7IwmuKe4HEqwNQt4+C7O1uDQ==",
    "public_key": "9919f4f16975452dc536dd0f5cd7a8e83104b774f023f7b8ae33ea05d270eaa8"
  },
  "id": 1
}
```

### Response
```json
{
  "jsonrpc": "2.0",
  "result": {
    "tx_hash": "970b93eafc09d095f168e2d41e26201497d6bfeea97ebcb37d7d5dc3e16f0685",
    "status": "pending",
    "propagated": true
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
    "hash": "3585afc98a20b8db1d7e9b34883c7b33b151b700e051270d87e19ed6a8428303"
  },
  "id": 1
}
```

---

## 7. Come Generare Hash e Firma

### Prerequisiti
- Coppia di chiavi Ed25519 (private key 32 bytes, public key 32 bytes)

### Processo

1. **Serializza i dati in JSON** (ordine delle chiavi consistente)
```javascript
const data = { prompt: "Hello", response: "World" };
const jsonString = JSON.stringify(data);
// '{"prompt":"Hello","response":"World"}'
```

2. **Calcola SHA-256 dell'JSON**
```javascript
const crypto = require('crypto');
const hash = crypto.createHash('sha256').update(jsonString).digest('hex');
// '7ce6744d8015881dd7dbf8a093f9c68f43f668c326633c9b06bed0798c22a306'
```

3. **Firma l'hash con Ed25519**
```javascript
const { sign } = require('tweetnacl');
const signature = sign.detached(Buffer.from(hash, 'hex'), privateKey);
const signatureBase64 = Buffer.from(signature).toString('base64');
```

4. **Invia alla blockchain**
```javascript
const response = await fetch('http://localhost:8545/tx/submit', {
  method: 'POST',
  headers: {
    'Content-Type': 'application/json',
    'X-API-Key': 'slimbc_...'
  },
  body: JSON.stringify({
    data_hash: hash,
    signature: signatureBase64,
    public_key: publicKeyHex
  })
});
```

### Esempio Completo (Node.js)
```javascript
const crypto = require('crypto');
const nacl = require('tweetnacl');

// Genera chiavi (una volta, salvale!)
const keyPair = nacl.sign.keyPair();
const privateKey = keyPair.secretKey;  // 64 bytes (include public key)
const publicKey = keyPair.publicKey;   // 32 bytes
const publicKeyHex = Buffer.from(publicKey).toString('hex');

// Dati da certificare
const data = {
  prompt: "Qual è la capitale dell'Italia?",
  response: "Roma",
  model: "gpt-4",
  timestamp: Date.now()
};

// 1. Serializza
const jsonString = JSON.stringify(data);

// 2. Hash SHA-256
const hash = crypto.createHash('sha256').update(jsonString).digest();
const hashHex = hash.toString('hex');

// 3. Firma Ed25519
const signature = nacl.sign.detached(hash, privateKey);
const signatureBase64 = Buffer.from(signature).toString('base64');

// 4. Invia
const response = await fetch('https://slimbc.frux.pro/tx/submit', {
  method: 'POST',
  headers: {
    'Content-Type': 'application/json',
    'X-API-Key': 'slimbc_uj7-BQeJD0qAmWNfHF8YozpFuR2Exfb3HKUasJ9q41I'
  },
  body: JSON.stringify({
    data_hash: hashHex,
    signature: signatureBase64,
    public_key: publicKeyHex,
    metadata: {
      source: 'post-hoc',
      ai_provider: 'openai',
      model: 'gpt-4'
    }
  })
});

const result = await response.json();
console.log('TX Hash:', result.tx_hash);
```

---

## 8. Codici di Errore

| HTTP Status | Codice | Messaggio | Descrizione |
|-------------|--------|-----------|-------------|
| 400 | -32602 | Invalid params | Parametri mancanti o invalidi |
| 400 | -32003 | Invalid signature | Firma non valida |
| 401 | - | Unauthorized | API key mancante o invalida |
| 404 | - | Not found | TX o hash non trovato |
| 500 | -32603 | Internal error | Errore interno del server |

### Esempio Errore
```json
{
  "error": "Invalid signature",
  "statusCode": 400
}
```

---

## 9. Best Practices

### Retry Logic
```javascript
async function submitWithRetry(txData, maxRetries = 3) {
  for (let i = 0; i < maxRetries; i++) {
    try {
      const response = await fetch('https://slimbc.frux.pro/tx/submit', {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          'X-API-Key': API_KEY
        },
        body: JSON.stringify(txData)
      });

      if (response.ok) {
        return await response.json();
      }

      if (response.status >= 500) {
        // Server error, retry
        await sleep(1000 * (i + 1));
        continue;
      }

      // Client error, don't retry
      throw new Error(await response.text());
    } catch (err) {
      if (i === maxRetries - 1) throw err;
      await sleep(1000 * (i + 1));
    }
  }
}
```

### Verifica Post-Submit
Dopo aver ricevuto `tx_hash`, attendi ~1-2 secondi e verifica:
```javascript
const txHash = result.tx_hash;

// Attendi conferma
await sleep(2000);

// Verifica
const verification = await fetch(`https://slimbc.frux.pro/tx/${txHash}`, {
  headers: { 'X-API-Key': API_KEY }
});
const txInfo = await verification.json();

if (txInfo.block_height) {
  console.log(`Confermato nel blocco ${txInfo.block_height}`);
}
```

### Alta Disponibilità

In produzione, usa l'endpoint pubblico `https://slimbc.frux.pro` che gestisce automaticamente il load balancing tra i nodi.

---

## 10. Riepilogo Endpoint

| Metodo | Endpoint | Auth | Descrizione |
|--------|----------|------|-------------|
| GET | `/health` | No | Health check |
| GET | `/` | No | Info nodo |
| GET | `/chain/info` | No | Info blockchain |
| GET | `/chain/block/:id` | Sì | Ottieni blocco |
| POST | `/tx/submit` | Sì | Sottometti transazione |
| GET | `/tx/:hash` | Sì | Ottieni transazione |
| GET | `/verify/:hash` | **No** | Verifica hash (pubblico) |
| POST | `/rpc` | Sì | JSON-RPC endpoint |

---

## Contatti

Per problemi di integrazione contattare il team infrastruttura.
