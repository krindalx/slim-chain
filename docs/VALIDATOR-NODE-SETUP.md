# SLIM-CHAIN Validator Node Setup

Guida completa per configurare un nodo validatore esterno che partecipa al consenso della rete SLIM-CHAIN.

## Prerequisiti

- Docker e Docker Compose installati
- Porta TCP 30303 esposta su Internet (port forwarding sul router)
- Almeno 2GB RAM e 10GB disco
- Connessione stabile

## Architettura

```
┌─────────────────────────────────────────────────────────────────┐
│                    SLIM-CHAIN Network                           │
│                                                                 │
│  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐          │
│  │ slim-node-1  │  │ slim-node-2  │  │ slim-node-3  │          │
│  │ (Validator)  │──│ (Validator)  │──│ (Validator)  │          │
│  │  :30303      │  │  :30303      │  │  :30303      │          │
│  └──────┬───────┘  └──────────────┘  └──────────────┘          │
│         │                                                       │
│         │ P2P (TCP 30303)                                       │
│         │                                                       │
└─────────┼───────────────────────────────────────────────────────┘
          │
          │ Internet
          │
┌─────────┴───────────────────────────────────────────────────────┐
│  EXTERNAL VALIDATOR NODE (casa del collega)                     │
│                                                                 │
│  ┌──────────────────────────────────────────────────────────┐  │
│  │  Router                                                   │  │
│  │  Port Forward: 30303 (TCP) → 192.168.x.x:30303           │  │
│  └──────────────────────────────────────────────────────────┘  │
│                           │                                     │
│  ┌────────────────────────┴─────────────────────────────────┐  │
│  │  slim-validator                                           │  │
│  │  - RPC: localhost:8545                                    │  │
│  │  - P2P: 0.0.0.0:30303                                     │  │
│  │  - Validator Key: 0x...                                   │  │
│  └──────────────────────────────────────────────────────────┘  │
│                                                                 │
└─────────────────────────────────────────────────────────────────┘
```

## Step 1: Configurazione Router

Sul router di casa, configura il port forwarding:

| Porta Esterna | Porta Interna | Protocollo | Destinazione |
|---------------|---------------|------------|--------------|
| 30303 | 30303 | TCP | IP del server (es. 192.168.1.100) |

**Opzionale** (per accesso RPC dall'esterno):
| Porta Esterna | Porta Interna | Protocollo | Destinazione |
|---------------|---------------|------------|--------------|
| 8545 | 8545 | TCP | IP del server |

## Step 2: Generare Validator Key

Ogni validatore ha bisogno di una chiave privata unica. Genera una nuova:

```bash
# Genera una chiave privata casuale (64 caratteri hex)
openssl rand -hex 32
```

Output esempio: `a1b2c3d4e5f6...` (64 caratteri)

La chiave completa sarà: `0xa1b2c3d4e5f6...`

**IMPORTANTE**: Salva questa chiave in modo sicuro! Chi ha la chiave può validare come te.

## Step 3: Creare docker-compose.yml

Crea una cartella per il nodo e il file `docker-compose.yml`:

```bash
mkdir slim-validator && cd slim-validator
```

```yaml
# docker-compose.yml
version: '3.8'

services:
  slim-validator:
    image: slimchain/node:latest  # O build locale
    container_name: slim-validator
    environment:
      # Configurazione base
      - RUST_LOG=info
      - NODE_NAME=validator-esterno
      - RPC_PORT=8545
      - P2P_PORT=30303

      # Chain ID (deve matchare la mainnet)
      - CHAIN_ID=slim-testnet-1

      # Peers iniziali (nodi della mainnet)
      - PEERS=slimbc.frux.pro:30303

      # La TUA chiave di validatore (CAMBIALA!)
      - VALIDATOR_KEY=0x<LA_TUA_CHIAVE_PRIVATA_QUI>

      # Abilita validazione
      - VALIDATOR=true

    ports:
      - "8545:8545"   # RPC locale
      - "30303:30303" # P2P (deve essere esposta su Internet)

    volumes:
      - slim-data:/data

    restart: unless-stopped

volumes:
  slim-data:
```

## Step 4: Configurazione Alternativa (senza build)

Se non vuoi buildare l'immagine, puoi usare il Dockerfile direttamente. Crea questa struttura:

```
slim-validator/
├── docker-compose.yml
├── Dockerfile
└── .env
```

**Dockerfile** (copia da SLIM-CHAIN/Dockerfile della mainnet):
```dockerfile
# Copia il Dockerfile dal repository SLIM-CHAIN
```

**.env** (per non esporre la chiave nel docker-compose):
```bash
VALIDATOR_KEY=0xa1b2c3d4e5f6...
NODE_NAME=validator-marco
```

**docker-compose.yml** aggiornato:
```yaml
version: '3.8'

services:
  slim-validator:
    build: .
    container_name: slim-validator
    env_file: .env
    environment:
      - RUST_LOG=info
      - RPC_PORT=8545
      - P2P_PORT=30303
      - CHAIN_ID=slim-testnet-1
      - PEERS=slimbc.frux.pro:30303
      - VALIDATOR=true
    ports:
      - "8545:8545"
      - "30303:30303"
    volumes:
      - slim-data:/data
    restart: unless-stopped

volumes:
  slim-data:
```

## Step 5: Avviare il Nodo

```bash
# Build e avvio
docker-compose up -d

# Verifica logs
docker-compose logs -f

# Verifica connessione ai peers
curl http://localhost:8545/health
```

## Step 6: Verifica Sincronizzazione

```bash
# Block number corrente
curl -X POST -H "Content-Type: application/json" \
  -d '{"jsonrpc":"2.0","method":"eth_blockNumber","params":[],"id":1}' \
  http://localhost:8545/

# Stato sync
curl -X POST -H "Content-Type: application/json" \
  -d '{"jsonrpc":"2.0","method":"eth_syncing","params":[],"id":1}' \
  http://localhost:8545/

# Info nodo
curl -X POST -H "Content-Type: application/json" \
  -d '{"jsonrpc":"2.0","method":"slim_nodeInfo","params":[],"id":1}' \
  http://localhost:8545/
```

## Step 7: Registrazione Validatore (se richiesto)

Se la rete richiede registrazione dei validatori:

```bash
# Ottieni l'indirizzo del tuo validatore dalla chiave
curl -X POST -H "Content-Type: application/json" \
  -d '{"jsonrpc":"2.0","method":"slim_validatorAddress","params":[],"id":1}' \
  http://localhost:8545/
```

Poi contatta l'amministratore della rete per aggiungere il tuo indirizzo alla lista dei validatori autorizzati.

## Troubleshooting

### Il nodo non si connette ai peers

1. Verifica che la porta 30303 sia aperta:
   ```bash
   # Da un altro PC su Internet
   nc -zv <TUO_IP_PUBBLICO> 30303
   ```

2. Controlla il firewall del server:
   ```bash
   sudo ufw allow 30303/tcp
   ```

3. Verifica il port forwarding sul router

### Il nodo si connette ma non valida

1. Verifica che `VALIDATOR=true` sia impostato
2. Verifica che la chiave sia corretta (inizia con `0x`, 66 caratteri totali)
3. Verifica che il tuo indirizzo sia nella lista validatori autorizzati

### Sync lento

1. Aggiungi più peers:
   ```yaml
   - PEERS=slimbc.frux.pro:30303,slim-node-2.frux.pro:30303
   ```

2. Verifica la connessione Internet

## Comandi Utili

```bash
# Riavvia il nodo
docker-compose restart

# Ferma il nodo
docker-compose down

# Aggiorna il nodo
docker-compose pull
docker-compose up -d

# Backup dei dati
docker run --rm -v slim-validator_slim-data:/data -v $(pwd):/backup \
  alpine tar czf /backup/slim-backup.tar.gz /data

# Pulisci e ricomincia da zero
docker-compose down -v
docker-compose up -d
```

## Alternativa: Light Node (senza port forwarding)

Se non puoi aprire porte sul router, usa il Light Node che si connette via WebSocket:

```bash
docker run -d -p 8545:8545 --name slim-node slimchain/light-node
```

Il Light Node:
- ✅ Sincronizza i blocchi
- ✅ Espone RPC locale
- ❌ NON partecipa al consenso
- ❌ NON può validare blocchi

Vedi: [light-node/README.md](../light-node/README.md)

## Contatti

Per registrazione validatore o supporto:
- Admin: admin@frux.pro
- Dashboard: https://frux.pro/slim
