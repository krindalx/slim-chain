# Fork Your Own SLIM-CHAIN

Questa guida spiega come creare la tua blockchain indipendente basata su SLIM-CHAIN e permettere ad altri di unirsi come nodi.

## Panoramica

```
┌─────────────────────────────────────────────────────────────┐
│                    LA TUA NUOVA CHAIN                        │
│                                                              │
│  Tu (fondatore):                                            │
│  - Forki il repo                                            │
│  - Configuri CHAIN_ID univoco                               │
│  - Generi chiavi validatori                                 │
│  - Avvii i nodi bootstrap                                   │
│                                                              │
│  Terze parti:                                               │
│  - Usano il node-template                                   │
│  - Si connettono ai tuoi bootstrap nodes                    │
│  - Diventano observer o validatori                          │
└─────────────────────────────────────────────────────────────┘
```

---

## Parte 1: Creare la Tua Chain (Fondatore)

### Step 1: Fork del Repository

```bash
# Forka su GitHub, poi clona
git clone https://github.com/TUO_USERNAME/slim-chain.git my-chain
cd my-chain
```

### Step 2: Configura l'Identità della Chain

Modifica il `CHAIN_ID` per renderlo univoco:

```bash
# .env
CHAIN_ID=my-awesome-chain-1
```

> **IMPORTANTE**: Il CHAIN_ID deve essere univoco. Due chain con lo stesso ID potrebbero confondersi se i nodi si connettono accidentalmente.

### Step 3: Genera le Chiavi dei Validatori

```bash
# Genera chiavi per i tuoi validatori iniziali
./scripts/generate-keys.sh 3  # Genera 3 coppie di chiavi

# Output:
# Validator 1:
#   Private: 0x3b497e245ccca5774ff59ecc9b56e24d235004c15b86cf660d4f15cff6e94638
#   Public:  0x8a2f...
# Validator 2:
#   Private: 0x63d4bcca861e528b2a4b54f55e106254854199d567f53712063befd208fe7ca2
#   Public:  0x7b3e...
# ...
```

Salva queste chiavi in modo sicuro (NON committarle su git!).

### Step 4: Configura il Genesis

Modifica `docker-compose.yml` con le tue chiavi:

```yaml
services:
  my-node-1:
    environment:
      - CHAIN_ID=my-awesome-chain-1
      - VALIDATOR_MODE=true
      - VALIDATOR_KEY=0x...tua_chiave_privata_1...
      - GENESIS_VALIDATORS=0xpubkey1,0xpubkey2,0xpubkey3
      - IS_GENESIS=true
```

### Step 5: Avvia i Nodi Bootstrap

```bash
# Avvia la tua rete
docker-compose up -d

# Verifica che funzioni
curl http://localhost:8545/health
curl http://localhost:8545/chain/info
```

### Step 6: Esponi i Bootstrap Nodes

I tuoi nodi devono essere raggiungibili pubblicamente. Opzioni:

1. **DNS dedicato**: `node1.my-chain.io`, `node2.my-chain.io`
2. **IP pubblici**: `203.0.113.10:30303`, `203.0.113.11:30303`
3. **Reverse proxy**: Cloudflare, nginx, etc.

### Step 7: Documenta per la Community

Crea un file `JOINING.md` nel tuo repo fork:

```markdown
# Come Unirsi a MY-CHAIN

## Informazioni Rete
- **Chain ID**: my-awesome-chain-1
- **Bootstrap Nodes**:
  - node1.my-chain.io:30303
  - node2.my-chain.io:30303
- **Explorer**: https://explorer.my-chain.io (opzionale)

## Quick Start
Vedi la cartella `node-template/` per configurazioni pronte all'uso.
```

---

## Parte 2: Unirsi a una Chain Esistente (Terze Parti)

### Prerequisiti

- Docker e Docker Compose installati
- Accesso a internet
- Informazioni sulla chain (CHAIN_ID, bootstrap nodes)

### Step 1: Usa il Node Template

```bash
cd node-template
cp .env.example .env
```

### Step 2: Configura la Connessione

Modifica `.env` con le informazioni fornite dal fondatore:

```bash
# .env
CHAIN_ID=my-awesome-chain-1
PEERS=node1.my-chain.io:30303,node2.my-chain.io:30303

# Per observer (default, consigliato per iniziare)
VALIDATOR_MODE=false

# Per validatore (richiede approvazione del fondatore)
# VALIDATOR_MODE=true
# VALIDATOR_KEY=0x...tua_chiave_privata...
```

### Step 3: Avvia il Nodo

```bash
docker-compose up -d

# Verifica sincronizzazione
docker-compose logs -f
```

Il nodo inizierà a sincronizzare i blocchi dalla rete.

### Step 4: Verifica Connessione

```bash
# Controlla lo stato
curl http://localhost:8545/health

# Verifica che sia sulla chain giusta
curl http://localhost:8545/chain/info
# Dovrebbe mostrare: {"chain_id": "my-awesome-chain-1", ...}

# Controlla i peer connessi
curl http://localhost:8545/network/peers
```

### Step 5: (Opzionale) Diventare Validatore

Per diventare validatore devi:

1. **Generare una chiave**:
   ```bash
   ./scripts/generate-keys.sh 1
   ```

2. **Contattare il fondatore** con la tua chiave pubblica

3. **Attendere approvazione** - Il fondatore deve aggiungerti alla lista validatori

4. **Configurare il nodo**:
   ```bash
   # .env
   VALIDATOR_MODE=true
   VALIDATOR_KEY=0x...tua_chiave_privata...
   ```

5. **Riavviare**:
   ```bash
   docker-compose down && docker-compose up -d
   ```

---

## Architettura dei Ruoli

| Ruolo | Può leggere | Può scrivere | Produce blocchi | Chiave richiesta |
|-------|-------------|--------------|-----------------|------------------|
| Observer | ✅ | ❌ | ❌ | No |
| Full Node | ✅ | ✅ | ❌ | No |
| Validatore | ✅ | ✅ | ✅ | Sì (approvata) |

### Quando usare cosa:

- **Observer**: API pubbliche, explorer, monitoring
- **Full Node**: Applicazioni che inviano transazioni
- **Validatore**: Partecipare al consenso (richiede fiducia)

---

## Sicurezza

### Per il Fondatore

1. **Non committare chiavi private** - Usa `.gitignore`
2. **Backup delle chiavi** - Conservale offline
3. **Firewall** - Esponi solo le porte necessarie (8545 RPC, 30303 P2P)
4. **Monitora** - Imposta alerting sui nodi

### Per chi si Unisce

1. **Verifica CHAIN_ID** - Assicurati di connetterti alla chain giusta
2. **Verifica bootstrap nodes** - Usa solo endpoint ufficiali
3. **Non condividere chiavi private** - Mai, con nessuno
4. **Backup** - Salva la tua chiave se sei validatore

---

## Troubleshooting

### Il nodo non si sincronizza

```bash
# Verifica connettività ai peer
curl http://localhost:8545/network/peers

# Se vuoto, controlla:
# 1. PEERS configurato correttamente?
# 2. Firewall blocca porta 30303?
# 3. Bootstrap nodes sono online?
```

### Chain ID mismatch

```
Error: Chain ID mismatch. Expected: my-chain-1, Got: other-chain
```

Stai cercando di connetterti a una chain diversa. Verifica il `CHAIN_ID` nel tuo `.env`.

### Validatore non produce blocchi

1. Verifica `VALIDATOR_MODE=true`
2. Verifica che la chiave sia nella lista validatori approvati
3. Controlla i log: `docker-compose logs -f`

---

## Esempio Completo

### Fondatore crea "GameFi Chain"

```bash
# 1. Fork e configura
CHAIN_ID=gamefi-mainnet-1
GENESIS_VALIDATORS=0xabc...,0xdef...,0x123...

# 2. Avvia 3 validatori
docker-compose up -d

# 3. Pubblica info
echo "Bootstrap: node1.gamefi.io:30303, node2.gamefi.io:30303"
```

### Giocatore si unisce come observer

```bash
# 1. Configura
CHAIN_ID=gamefi-mainnet-1
PEERS=node1.gamefi.io:30303,node2.gamefi.io:30303
VALIDATOR_MODE=false

# 2. Avvia
docker-compose up -d

# 3. Usa
curl http://localhost:8545/chain/info
```

---

## Risorse

- [SLIM-RPC Specification](./SLIM-RPC-SPEC.md)
- [API Integration Guide](./API-INTEGRATION-GUIDE.md)
- [Validator Node Setup](./VALIDATOR-NODE-SETUP.md)
