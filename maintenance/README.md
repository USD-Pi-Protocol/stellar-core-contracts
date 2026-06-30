# STBL Indexer And TTL Maintenance

This package runs the STBL protocol indexer, API, PostgreSQL database, and
Soroban storage TTL maintenance service.

## Domain-Oriented Architecture

The maintenance directory strictly separates core daemon logic from operational developer scripts:
- **`maintenance/src/`**: Contains ONLY the core production services (`config`, `core`, `db`, `services`).
- **`maintenance/archive/`**: Contains all operational/CLI tools intended for manual developer execution (e.g., `test-transfer.ts`, `test-alice-deposit.ts`, or validation queries). These scripts can be run via `npx ts-node` when debugging the network locally.

## Services

- `postgres`: stores contracts, ledger keys, events, checkpoints, and maintenance runs.
- `ledger-indexer`: authoritative indexer based on `LedgerCloseMeta`.
- `event-indexer`: builds holder, role, blacklist, and other event-backed views.
- `maintenance-api`: exposes health, coverage, and indexed data.
- `maintenance-runner`: audits, restores, extends, and verifies ledger-key TTL.

The ledger indexer is authoritative for storage-key lifecycle state. Events and
snapshots enrich the data, but maintenance is blocked until authoritative
coverage is complete.

## Requirements

For the recommended Docker installation:

- Git
- Docker Engine or Docker Desktop
- Docker Compose v2
- A Stellar RPC endpoint with enough ledger history for `LEDGER_START`
- The correct `deployments.json` entries for the selected tag and network
- A funded Stellar source account for maintenance transactions

Node.js, PostgreSQL, Go, Rust, and Stellar CLI are not required on the host.

## Configuration

The application reads runtime values from `maintenance/.env`.
Docker Compose also substitutes `${...}` values from the shell or the root
`.env` file.

Create or edit `maintenance/.env`:

```ini
# General Setup
NETWORK=testnet
TAG=indexing
RPC_URL=https://soroban-testnet.stellar.org
LEDGER_START=3237687

# Database and API
DATABASE_URL="postgresql://stbl:change-me@postgres:5432/stbl_maintenance"
API_PORT=8080
API_KEY=replace-with-a-long-random-value

# Daemon Maintenance Configuration
SOURCE_SECRET=S...
MAX_INGESTION_LAG=20
LEDGER_PAGE_SIZE=100
MAINTENANCE_BATCH_SIZE=50
MAINTENANCE_INTERVAL_SECONDS=86400

# Legacy Dev Flags
NODE_TLS_REJECT_UNAUTHORIZED=0
```

Important:

- **`TAG` is not a logging tag!** It acts as the JSON root key used to parse `maintenance/deployments.json`. The indexer will specifically look for your contracts under `deployments[TAG][NETWORK]`.
- **`LEDGER_START`** must be at or before the earliest required deployment ledger (e.g., the exact ledger sequence where your Mainnet contracts were deployed). If set incorrectly, the indexer will either fail or waste hours syncing useless history.
- **Hot-Swapping Config**: Because `.env` is parsed at runtime and `deployments.json` is mounted as a live Docker volume (`:ro`), you **do not** need to run `make build` when you change network configurations. Simply run `make clean` (to wipe the old DB) and `make up` to reboot!
- The RPC provider must retain history back to `LEDGER_START`.
- `API_PORT` in the root `.env` selects the host port. The container always
  listens on port `8080`.
- Never commit `SOURCE_SECRET`, database passwords, or `API_KEY`.
- Do not set `NODE_TLS_REJECT_UNAUTHORIZED=0`.


## Confirm The Deployment Set

Before starting the indexers, confirm that the selected tag contains only the
contracts intended for this database:

```bash
grep -A 80 '"indexing"' maintenance/deployments.json
```

Each database should normally represent one network and one active deployment
set. Reusing a database containing older deployments causes old and new
contracts to appear together in `/v1/holders` and `/v1/roles`.

## Fresh Installation

Run these commands from the repository root.

Build the images and start PostgreSQL:

```bash
make build
make up-db
make migrate
```

Discover the configured deployments:

```bash
make resolve-deployments
```

Backfill authoritative ledger metadata:

```bash
make backfill LEDGER=<EARLIEST_REQUIRED_LEDGER>
```

Start all long-running services:

```bash
make up
make ps
```

Do not run maintenance until the backfill is complete and coverage reports
`maintenanceAllowed: true`.

## Starting With A Truly Empty Database

Stopping containers does not delete PostgreSQL data. Docker preserves it in the
`postgres-data` volume.

First inspect the existing database:

```bash
docker compose exec -T postgres psql -U stbl -d stbl_maintenance \
  -c "SELECT contract_id,name,active FROM contracts ORDER BY name;"
```

If this is a disposable test environment and a complete reset is intended:

```bash
make clean
make up-db
make migrate
```

`docker compose down -v` permanently deletes the local indexed database. Never
use it on a production server without a verified backup.

## Verification

Check container state and logs:

```bash
make ps
make logs-indexer
make logs-events
make logs-api
```

You can also drop directly into the PostgreSQL database shell at any time to verify indexed data:
```bash
make dbshell
# stbl_maintenance=# SELECT * FROM ledger_ingestion;
```

When `API_KEY` is configured:

```bash
export API_KEY='your-api-key'
curl -H "Authorization: Bearer $API_KEY" http://localhost:8080/health
curl -H "Authorization: Bearer $API_KEY" http://localhost:8080/v1/coverage
curl -H "Authorization: Bearer $API_KEY" "http://localhost:8080/v1/holders?limit=20"
curl -H "Authorization: Bearer $API_KEY" "http://localhost:8080/v1/roles?limit=20"
curl -H "Authorization: Bearer $API_KEY" "http://localhost:8080/v1/blacklists?limit=20"
curl -H "Authorization: Bearer $API_KEY" http://localhost:8080/v1/key-families
```

Healthy authoritative coverage requires:

```text
historicalReplayComplete=true
ledgerGaps=0
unresolvedErrors=0
unverifiedKeys=0
ingestionLag<=MAX_INGESTION_LAG
maintenanceAllowed=true
```

Also verify that API rows use addresses from the selected deployment tag:

```bash
curl -H "Authorization: Bearer $API_KEY" \
  "http://localhost:8080/v1/roles?contractId=<NEW_CONTRACT_ID>"

curl -H "Authorization: Bearer $API_KEY" \
  "http://localhost:8080/v1/holders?contractId=<NEW_CONTRACT_ID>"
```

If unfiltered endpoints show old contract addresses, the PostgreSQL volume was
reused or old contracts remain active in the database.

## Manual Maintenance
> [!NOTE]
> The `maintenance-runner` automatically audits and extends expiring contracts in the background based on `MAINTENANCE_INTERVAL_SECONDS`. The commands below are only needed if you want to instantly force a manual TTL refresh.

Run a read-only plan:

```bash
make maint-plan
```

Create an audit:

```bash
make maint-audit
```

Use the returned audit run ID to apply maintenance:

```bash
make maint-apply AUDIT_ID=<AUDIT_RUN_ID>
```

Verify the apply run:

```bash
make maint-verify APPLY_ID=<APPLY_RUN_ID>
```

Persistent keys are extended when fewer than `500,000` ledgers remain and are
extended to `2,500,000`. Contract instance and WASM keys use a `100,000`
threshold and are extended to `500,000`.

The scheduler repeats the audit/apply/verify sequence according to
`MAINTENANCE_INTERVAL_SECONDS`. It will refuse to submit transactions when
authoritative coverage is incomplete.

## Server Installation

Recommended minimum server setup:

- Linux server with Docker Engine and Compose v2
- Persistent disk for Docker volumes
- Firewall allowing SSH and the chosen public API/reverse-proxy ports
- HTTPS reverse proxy such as Nginx, Caddy, or a managed load balancer
- API authentication enabled
- Automated PostgreSQL backups

Clone and configure:

```bash
git clone <REPOSITORY_URL>
cd stellar-core-contracts-dev
nano maintenance/.env
nano .env
```

Build and initialize using the Fresh Installation steps above. Confirm health
locally before exposing the API:

```bash
curl -H "Authorization: Bearer $API_KEY" http://127.0.0.1:8080/health
```

Do not expose PostgreSQL port `5432` publicly. Prefer keeping port `8080`
private and forwarding HTTPS traffic from a reverse proxy.

Example reverse-proxy destination:

```text
http://127.0.0.1:8080
```

After a server restart:

```bash
docker compose up -d
docker compose ps
```

All long-running services use `restart: unless-stopped`.

## Backup And Restore

Create a PostgreSQL backup:

```bash
docker compose exec -T postgres pg_dump \
  -U stbl -d stbl_maintenance -Fc > stbl-maintenance.dump
```

Restore into an empty database:

```bash
cat stbl-maintenance.dump | docker compose exec -T postgres pg_restore \
  -U stbl -d stbl_maintenance --clean --if-exists
```

Test production backups regularly on a separate database.

## Updating The Application

```bash
git pull
make build
make migrate
docker compose up -d --force-recreate
make ps
```

Then check `/health`, `/v1/coverage`, and service logs.

## Troubleshooting

### Event indexer reports a provider filter limit

Check how many active contracts are in the database:

```bash
docker compose exec -T postgres psql -U stbl -d stbl_maintenance \
  -c "SELECT count(*) FROM contracts WHERE network='testnet' AND active=true;"
```

The RPC request supports at most 25 active contract IDs per stream. The event
indexer now assigns contracts to stable persisted streams automatically.
Running streams are immutable: adding contracts does not reshuffle or change
their filter sets and therefore does not invalidate their cursors.

Inspect assignments and checkpoints:

```bash
docker compose exec -T postgres psql -U stbl -d stbl_maintenance \
  -c "SELECT esa.stream_number,count(*) AS contracts,ec.ledger,ec.updated_at FROM event_stream_assignments esa LEFT JOIN event_checkpoints ec ON ec.network=esa.network AND ec.stream='protocol-events-' || esa.stream_number::text WHERE esa.network='testnet' GROUP BY esa.stream_number,ec.ledger,ec.updated_at ORDER BY esa.stream_number;"
```

Newly discovered contracts receive a durable historical backfill through their
discovery ledger. Check pending or failed work with:

```bash
docker compose exec -T postgres psql -U stbl -d stbl_maintenance \
  -c "SELECT contract_id,start_ledger,target_ledger,ledger,status,error FROM event_contract_backfills WHERE network='testnet' ORDER BY created_at;"
```

After deploying this durability change, old `protocol-events` checkpoints must
not be trusted. The new `protocol-events-N` streams begin from `LEDGER_START`.
Set that value to a verified ledger still covered by the RPC provider before
starting `indexer sync`.

### Holders contain `account: null`

Check for keys whose readable native key has not been restored:

```bash
docker compose exec -T postgres psql -U stbl -d stbl_maintenance \
  -c "SELECT contract_name,key_type,count(*) FROM storage_keys WHERE native_key='{}'::jsonb GROUP BY contract_name,key_type ORDER BY contract_name,key_type;"
```

Run the native-key restoration utility only after confirming the XDR keys and
database backup:

```bash
docker compose run --rm ledger-indexer \
  exec -- npx ts-node src/db/restore-native-keys.ts
```

### Health returns `503 degraded`

Read `/v1/coverage`. Maintenance remains blocked when there are ledger gaps,
ingestion errors, excessive authoritative or event-stream lag, incomplete
replay, unverified keys, or pending/failed contract event backfills.

### API container is unhealthy

Confirm that the host `API_PORT` in the root `.env` is available, then recreate
the API. The container itself always listens on port `8080`:

```bash
docker compose up -d --force-recreate maintenance-api
docker compose logs --tail=100 maintenance-api
```

### Historical backfill fails

The RPC provider may not retain `LEDGER_START`. Use a history-capable provider
or begin indexing before deploying a fresh contract set. Do not mark replay
complete when required ledgers are unavailable.

## Local TypeScript Checks

```bash
cd maintenance
npm ci
npm run typecheck
npm test
```

## Lightweight WASM TTL Service (Alternative)

If you do not want to run the full PostgreSQL indexer ecosystem above and only need to extend the **WASM Code Hashes**, you can use the lightweight WASM TTL daemon.

This service dynamically extends the WASM Time-To-Live (TTL) for all smart contracts deployed by the `stbl-maintenance` infrastructure. It reads the contract locations dynamically from `deployments.json` so you do not have to hardcode new addresses. It runs as a native Node.js background loop (`setInterval`), removing the need for external cron dependencies, heavy databases, or the `ledger-indexer`.

*Note: This script ONLY extends WASM Hashes (`ContractCode`). It does NOT extend `ContractInstance` or `ContractData` (like user balances). You must use the full indexer ecosystem if you want to prevent user balances from expiring.*

### Environment Variables
The service reads the following configuration from your `maintenance/.env` file:

```ini
# General
NETWORK=testnet
TAG=indexing
RPC_URL=https://soroban-testnet.stellar.org

# Authentication
SOURCE_SECRET=S.... # The secret key that pays the transaction fees to extend TTL

# TTL Service specific
TTL_EXTEND_TO=500000        # How many ledgers to extend the WASM to (~2 years)
TTL_WARNING_LEDGERS=50000   # The threshold at which the service will extend the TTL (~3 months)
TTL_INTERVAL_HOURS=12       # How often the daemon checks the blockchain (default 12h)
TX_FEE="100000"             # Fee for the extension transaction
```

### Running the WASM TTL Service

You can start the background service manually for testing:
```bash
npm run start:ttl-service
```

#### Docker Integration
Since this script acts as a continuous loop daemon (using `do { ... } while (true)`), it is perfectly suited to be run in a lightweight Docker container, alongside the existing `stbl-maintenance-maintenance-runner`.
