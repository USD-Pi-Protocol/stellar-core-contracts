# 🛡️ STBL Protocol State Guardian: Maintenance Engine

This directory contains the production-grade **State Guardian Engine** for the STBL protocol on Stellar Testnet (Soroban). It is designed to autonomously crawl the protocol to identify active and persistent states, automatically restore any archived keys, and perform verifiable "touch" operations to prevent future data archival.

---

## 🚀 The Single-Command Guardian Sentinel

We have consolidated the entire audit, auto-healing unarchiver, and heartbeat extension routines into a single, unified master script:

```bash
npm run guardian
```

### What the Guardian Sentinel Does:
```mermaid
graph TD
    A[Start: npm run guardian] --> B[Phase 1: Deep State Audit]
    B --> C{Any Archived Keys? TTL: 0}
    C -- Yes --> D[Phase 2: Dynamic Hex-Key Unarchiving]
    D --> E[Phase 3: Heartbeat TTL Extensions]
    C -- No --> E
    E --> F[Registry & Assets Touched]
    E --> G[NFT Metadata & Owners Touched]
    E --> H[Distributor Staking Positions Touched]
    E --> I[Governance & Infrastructure Touched]
    F & G & H & I --> J[Final Status: 100% Secured]
    style J fill:#1b4d3e,stroke:#2e7d32,stroke-width:2px;
```

---

## 📂 Included Components

Following a meticulous cleanup, the folder contains only the essential elements required for continuous maintenance:

*   **`guardian-engine.ts`** (Master Sentinel): The consolidated main runner file executing Phase 1 (Audit), Phase 2 (Restore), and Phase 3 (TTL Extension).
*   **`ttl-extend.ts`**: Standalone heartbeat script to touch active states on-chain.
*   **`hex_key_restoration.js`**: Standalone dynamic unarchiver command tool.
*   **`capture_all_contracts.js`**: Standalone comprehensive state crawling engine.
*   **`capture_assets.js`**: Fetches registered asset configurations.
*   **`multi-contract-deploy.ts`** & **`deployment-manager.ts`**: TypeScript core helpers for transaction builds and deployments extraction.
*   **`PROTOCOL_STATE_SNAPSHOT/`**: The clean offline audit database folder containing localized JSON snapshots of every contract's storage.

---

## ⚙️ Configuration

The engine reads configurations from a local `.env` file:

```ini
NETWORK=testnet
TAG=stbl-testnet
SOURCE_SECRET=SCUTH6FW77HF3YKRU77UBN3DS7UDQMJTGUKNIAAXVQ6LOXE5HYECDVKI
RPC_URL=https://soroban-testnet.stellar.org
DEPLOYMENT_FILE_PATH=../../deployments.json
```

---

## 📝 Running Heartbeat Only

If you only want to renew live entries without performing a state crawl audit or key unarchiving, run the standalone heartbeat:

```bash
npm run maintenance
```
