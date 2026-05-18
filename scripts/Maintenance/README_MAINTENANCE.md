# 🛡️ STBL Protocol State Guardian: Maintenance Engine

This directory contains the production-grade **State Guardian Engine** for the STBL protocol on Stellar Testnet (Soroban). It is designed to autonomously crawl the protocol to identify active and persistent states, automatically restore any archived keys using the Stellar CLI (to bypass JS SDK serialization bugs), and perform verifiable "touch" operations to prevent future data archival.

---

## 🚀 The Single-Command Guardian Sentinel

We have consolidated the entire audit, auto-healing unarchiver, and heartbeat extension routines into a single, unified master script:

```bash
npm install
npm run guardian
```

### How the Guardian Flow Works:

```mermaid
graph TD
    A[Start: npm run guardian] --> B[Phase 1: Deep State Audit & Crawl]
    B --> C[Generate Local JSON Snapshots]
    C --> D{Any Archived Keys? TTL: 0}
    D -- Yes --> E[Phase 2: Auto-Restore via Stellar CLI]
    E --> F[Phase 3: Selective Heartbeat Extensions]
    D -- No --> F
    F --> G[Check Instance/Persistent TTL Thresholds]
    G --> H[Invoke Contract Read Fns to Bump TTL]
    H --> I[Final Status: 100% Secured]
    style I fill:#1b4d3e,stroke:#2e7d32,stroke-width:2px;
```

#### Detailed Phase Breakdown:

1. **Phase 1: Deep State Audit**: The engine reads your `deployments.json` and scans the ledger for every contract. It builds exact XDR keys for critical persistent data (YLD NFT Metadata, USST Balances, Asset Deposits, Staking Data, and RBAC Roles). It outputs the active state and TTLs to the `PROTOCOL_STATE_SNAPSHOT/` directory.
2. **Phase 2: Automatic Unarchiving**: If the audit detects any expired entries (`TTL: 0`), it automatically triggers a restoration using `stellar contract restore` via the CLI. This effectively bypasses known XDR payload bugs in newer `@stellar/stellar-sdk` versions.
3. **Phase 3: Selective Heartbeat**: It checks the remaining TTL against strict safety thresholds (100k ledgers for Instances, 500k for Persistent keys). If a key is nearing expiration, it executes a smart contract read (e.g., `get_nft_data`, `version`) to force the Soroban runtime to reset the TTL back to maximum limits.

---

## 📂 Included Components

The folder contains a streamlined toolset required for continuous maintenance:

* **`guardian-engine.ts`** (Master Sentinel): The consolidated main runner file executing Phase 1 (Audit), Phase 2 (Restore via CLI), and Phase 3 (TTL Extension via Invokes).
* **`multi-contract-deploy.ts`** & **`deployment-manager.ts`**: TypeScript core helpers for transaction builds and deployments extraction.
* **`PROTOCOL_STATE_SNAPSHOT/`**: The clean offline audit database folder containing localized JSON snapshots of every contract's storage. Note: `MASTER_STATE_REPORT.json` provides a high-level summary of the protocol's health.

---

## ⚙️ Configuration

The engine reads configurations from a local `.env` file (copy from `dev.env` if applicable):

```ini
NETWORK=testnet
TAG=stbl-testnet
SOURCE_SECRET=SCUTH6FW77HF3YKRU77UBN3DS7UDQMJTGUKNIAAXVQ6LOXE5HYECDVKI
RPC_URL=https://soroban-testnet.stellar.org
DEPLOYMENT_FILE_PATH=./deployments.json
```
