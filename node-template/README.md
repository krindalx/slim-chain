# SLIM-CHAIN Node Template

Template per unirsi a una rete SLIM-CHAIN esistente come **observer** o **validatore**.

## Quick Start

### 1. Ottieni le informazioni della rete

Chiedi all'operatore della rete:
- **CHAIN_ID**: Identificatore univoco della chain
- **PEERS**: Indirizzi dei bootstrap nodes

### 2. Configura il nodo

```bash
# Copia la configurazione di esempio
cp .env.example .env

# Modifica con le tue impostazioni
nano .env
```

Esempio `.env`:
```bash
CHAIN_ID=my-network-1
PEERS=node1.mynetwork.io:30303,node2.mynetwork.io:30303
NODE_ID=my-observer-node
VALIDATOR_MODE=false
```

### 3. Avvia il nodo

```bash
docker-compose up -d
```

### 4. Verifica

```bash
# Stato del container
docker-compose ps

# Logs
docker-compose logs -f

# Health check
curl http://localhost:8545/health

# Info chain
curl http://localhost:8545/chain/info
```

## Modalità di Funzionamento

### Observer (Default)

Nodo read-only che sincronizza i blocchi ma non partecipa al consenso.

```bash
VALIDATOR_MODE=false
```

**Uso tipico**: API pubbliche, explorer, monitoring.

### Validatore

Nodo che partecipa attivamente alla produzione di blocchi.

```bash
VALIDATOR_MODE=true
VALIDATOR_KEY=0x...tua_chiave_privata...
```

**Requisiti**:
1. Generare una coppia di chiavi
2. Inviare la chiave PUBBLICA all'operatore
3. Attendere approvazione
4. Configurare la chiave PRIVATA nel `.env`

## Generare Chiavi (per Validatori)

```bash
# Dal repo principale slim-chain
./scripts/generate-keys.sh 1

# Output:
# Private Key: 0x3b497e245ccca5774ff59ecc9b56e24d235004c15b86cf660d4f15cff6e94638
# Public Key:  0x8a2f1b3c4d5e6f7a8b9c0d1e2f3a4b5c6d7e8f9a
#
# Invia SOLO la Public Key all'operatore!
```

## Comandi Utili

```bash
# Ferma il nodo
docker-compose down

# Riavvia
docker-compose restart

# Pulisci tutto (cancella dati locali)
docker-compose down -v

# Aggiorna all'ultima versione
docker-compose pull
docker-compose up -d
```

## Porte

| Porta | Descrizione | Deve essere aperta? |
|-------|-------------|---------------------|
| 8545 | RPC API | Solo se esponi API |
| 30303 | P2P Network | Sì (in/out) |

## Troubleshooting

### "Connection refused" ai peers

1. Verifica che i `PEERS` siano corretti
2. Controlla il firewall (porta 30303 deve essere aperta)
3. Verifica che i bootstrap nodes siano online

### "Chain ID mismatch"

Il `CHAIN_ID` nel tuo `.env` non corrisponde alla rete. Verifica con l'operatore.

### Il nodo non sincronizza

```bash
# Controlla i peer connessi
curl http://localhost:8545/network/peers

# Se 0 peers, problema di connettività
# Se >0 peers ma non sincronizza, aspetta (potrebbe richiedere tempo)
```

### Logs verbosi

```bash
# Aumenta il livello di log
RUST_LOG=debug docker-compose up
```

## Struttura File

```
node-template/
├── docker-compose.yml  # Configurazione Docker
├── .env.example        # Template configurazione
├── .env                # La TUA configurazione (non committare!)
└── README.md           # Questa guida
```

## Risorse

- [Documentazione completa](../docs/)
- [SLIM-RPC Specification](../docs/SLIM-RPC-SPEC.md)
- [Fork Your Own Chain](../docs/FORK-YOUR-OWN-CHAIN.md)
