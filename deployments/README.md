# STBL Protocol — Deployment Toolkit

TypeScript scripts for deploying and managing STBL protocol contracts on Stellar (Soroban). Handles core deployment, per-asset deployment, role management, upgrades, and emergency operations. All deployment addresses are saved to a local JSON file keyed by `TAG` + `NETWORK` so multiple environments can coexist.

---

## Prerequisites

| Requirement  | Version | Notes                                 |
| ------------ | ------- | ------------------------------------- |
| Node.js      | ≥ 18    |                                       |
| Yarn or npm  | any     | used for installing dependencies      |
| Rust + Cargo | stable  | required to build contract WASM files |
| Stellar CLI  | latest  | optional, useful for manual checks    |

---

## 1. Install dependencies

Run once from the `deployments/` directory:

```bash
yarn install
# or
npm install
```

---

## 2. Build contract WASM files

The deployer uploads compiled WASM binaries. Build them from the repo root before running any deployment:

```bash
# From repo root
cargo build --target wasm32v1-none --release
```

Compiled files are written to `../wasm32v1-none/release/`. The `.env` variable `BASE_PATH` points there by default.

---

## 3. Configure environment

Copy the example file and fill in your values:

```bash
cp .env.example .env
```

All commands in this guide are run from the `deployments/` directory and read `.env` automatically.

### Core variables (required for every command)

| Variable               | Description                                                      | Example                     |
| ---------------------- | ---------------------------------------------------------------- | --------------------------- |
| `SOURCE_SECRET`        | Deployer secret key (Stellar keypair)                            | `SXXX...`                   |
| `NETWORK`              | Target network                                                   | `testnet` or `mainnet`      |
| `TAG`                  | Deployment label — used to group contracts in `deployments.json` | `v0.1.1`                    |
| `BASE_PATH`            | Path to compiled WASM files                                      | `../wasm32v1-none/release/` |
| `DEPLOYMENT_FILE_PATH` | Where to save deployment addresses                               | `./deployments.json`        |
| `YLD_BASE_URI`         | Base URI for YLD NFT metadata                                    | `https://stbl-yld-uri.com/` |

> **TAG + NETWORK** together form the key for every saved deployment. Use a consistent tag across core and all asset deployments that belong to the same release. Changing the tag starts a fresh deployment group without overwriting anything.

---

## 4. Core protocol deployment

Deploys the four core contracts in order and wires them together:

1. USST Token
2. YLD Token
3. Register Contract (links USST + YLD)
4. Core Contract (links to Register)

Then runs initial configuration:

- Sets Core address in Register (`set_core`)
- Sets treasury to deployer address (`set_treasury`) — **transfer to Fireblocks after validation**
- Grants `MINTER_ROLE` to Core on both USST and YLD tokens

```bash
# From deployments/
npx ts-node src/deploy/core_deployer.ts
```

Each deployed contract is immediately saved to `deployments.json` under `[TAG][NETWORK]`. If a contract with the same name already exists under that tag/network, the script will prompt for confirmation before overwriting.

---

## 5. Asset deployment

Deploys one full asset stack and registers it in the protocol. Run once per asset.

**Requires core contracts to be deployed first.** The script checks `RegisterContract` in `deployments.json` and exits if it is not found.

What it deploys and configures:

1. Collateral token — **reused, not deployed**, if `TOKEN_ADDRESS` is set. The real collateral/RWA asset (e.g. BENJI, USDY) already exists on-chain and is never deployed by this protocol; the deploy-a-token fallback below only exists for dev/testnet runs with no real token available yet.
2. USDY Oracle (upstream SEP-40 price feed) — **reused, not deployed**, if `ORACLE_ADDRESS` is set. Use this when an oracle for the same RWA price feed has already been deployed for another asset. Otherwise deploys a fresh `UsdyOracle` quoting a price for the resolved collateral token.
3. Asset Oracle (links to the resolved oracle from step 2, sets `price_decimals` and `price_threshold`)
4. Calls `setup_asset` on the Asset Oracle to wire it to the resolved collateral token from step 1 — required before `fetch_price` works; skipping it bricks deposit/withdraw/yield-distribution for the asset
5. Asset Issuer
6. Asset Yield Distributor
7. Calls `add_asset` on Register (if `ASSET_ID` is empty)
8. Calls `setup_asset` on Register with all addresses, fees, limits, and durations

### Asset-specific variables

Fill these in `.env` before running:

| Variable                 | Description                                                                                                                                                       | Example                                       |
| ------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------- |
| `ASSET_ID`               | Leave empty to create new asset; set to existing ID to resume                                                                                                     | `` or `1`                                     |
| `ASSET_NAME`             | Human-readable name                                                                                                                                               | `BenJi`                                       |
| `ASSET_DESCRIPTION`      | Short description                                                                                                                                                 | `Franklin OnChain U.S. Government Money Fund` |
| `ASSET_TYPE`             | Asset type integer (see contract enum)                                                                                                                            | `1`                                           |
| `CONTRACT_TYPE`          | Contract type integer (LT=1, PT=2, DLT=3, DPT=4)                                                                                                                  | `1`                                           |
| `TOKEN_ADDRESS`          | Address of the real, already-deployed collateral token — set this in production; leave empty only for dev/testnet runs where a throwaway token should be deployed | `` or `CXXX...`                               |
| `TOKEN_NAME`             | Collateral token name (only used if `TOKEN_ADDRESS` is empty)                                                                                                     | `Benji`                                       |
| `TOKEN_SYMBOL`           | Collateral token symbol (only used if `TOKEN_ADDRESS` is empty)                                                                                                   | `BENJI`                                       |
| `TOKEN_DECIMALS`         | Token decimal places (only used if `TOKEN_ADDRESS` is empty)                                                                                                      | `6`                                           |
| `ORACLE_ADDRESS`         | Address of an already-deployed oracle to reuse (e.g. another asset tracking the same price feed) — leave empty to deploy a new USDY Oracle                        | `` or `CXXX...`                               |
| `USDY_MAX_DEVIATION_BPS` | Max allowed price move per update, basis points (only used for a fresh USDY Oracle deploy; contract hard-caps at `500`)                                           | `500`                                         |
| `USDY_MAX_AGE_SECONDS`   | Max price age before the USDY Oracle itself reports stale (only used for a fresh deploy; contract hard-caps at `1209600`, i.e. 14 days)                           | `604800`                                      |
| `ORACLE_PRICE_DECIMALS`  | Decimal places in oracle price feed — must match the resolved oracle's own `decimals()`                                                                           | `9`                                           |
| `ORACLE_PRICE_THRESHOLD` | Max age of price in seconds before the Asset Oracle adapter reports stale                                                                                         | `2592000`                                     |
| `ASSET_PRICE`            | Initial price (only used for a fresh USDY Oracle deploy)                                                                                                          | `1000000000`                                  |
| `DEPOSIT_FEE`            | Deposit fee in basis points (×10⁴)                                                                                                                                | `50`                                          |
| `WITHDRAW_FEE`           | Withdrawal fee in basis points                                                                                                                                    | `25`                                          |
| `INSURANCE_FEE`          | Insurance fee in basis points                                                                                                                                     | `10`                                          |
| `YIELD_FEE`              | Yield fee in basis points                                                                                                                                         | `100`                                         |
| `HAIR_CUT`               | Haircut amount                                                                                                                                                    | `0`                                           |
| `LIMIT`                  | Maximum total deposit cap (u128)                                                                                                                                  | `1000000000000`                               |
| `DURATION`               | Asset lock duration in seconds                                                                                                                                    | `2592000`                                     |
| `YIELD_DURATION`         | Minimum hold before yield claim in seconds                                                                                                                        | `86400`                                       |

```bash
# From deployments/
npx ts-node src/deploy/asset_deployer.ts
```

---

## 6. Deployment record (`deployments.json`)

Every deployed contract is saved automatically:

```json
{
    "deployments": {
        "v0.1.1": {
            "testnet": {
                "UsstToken": {
                    "address": "CXXX...",
                    "wasmCodeHash": "abc123...",
                    "caller": "GXXX...",
                    "lastUpdatedAt": "2025-01-01T00:00:00.000Z"
                },
                "YldToken": {},
                "RegisterContract": {},
                "CoreContract": {}
            }
        }
    }
}
```

- `DEPLOYMENT_FILE_PATH` controls the file name (default `./deployments.json`).
- `DEPLOYMENT_BACKUP_FILE` can be set in `.env` for a secondary backup copy.
- The file is **gitignored** — do not commit it. Store it securely.

---

## 7. Validate core setup

After core deployment, verify all addresses and roles are correctly wired:

```bash
npx ts-node src/validation/core-setup.ts
```

Checks:

- Register has correct YLD, USST, Core, and Treasury addresses
- Core has correct YLD, USST, and Register addresses
- `MINTER_ROLE` is granted to Core on both token contracts

Exits with code `1` if any check fails.

---

## 8. Other available scripts

### Access control

```bash
# Grant a role
npx ts-node src/access-control/grant-role.ts

# Revoke a role
npx ts-node src/access-control/revoke-role.ts

# Check a role
npx ts-node src/access-control/has-role.ts
```

### Upgrade contracts

```bash
# Deploy upgrader helper contract
npx ts-node src/migration/deploy_upgrader_contract.ts

# Execute upgrade (requires UPGRADER_ROLE on Fireblocks)
npx ts-node src/migration/upgrade_contract.ts
```

### Emergency operations

```bash
# Pause protocol token operations
npx ts-node src/emergency/pause.ts

# Disable a specific asset
npx ts-node src/emergency/disable-asset.ts

# Emergency withdraw (drains vault to treasury)
npx ts-node src/emergency/emergency-withdraw.ts
```

### Protocol operations

```bash
# Trigger yield distribution
npx ts-node src/execution/distribute-yield.ts

# Withdraw protocol fees to treasury
npx ts-node src/execution/withdraw-fees.ts

# Deposit (testing)
npx ts-node src/execution/deposit.ts

# Withdraw (testing)
npx ts-node src/execution/withdraw.ts
```

### Fireblocks utilities

```bash
# Fetch Stellar address for a Fireblocks vault
npx ts-node src/fireblocks/getStellarAddress.ts

# Check vault balance
npx ts-node src/fireblocks/fetchBalance.ts

# Transfer XLM to fund a vault
npx ts-node src/fireblocks/transferXLM.ts
```

Fireblocks scripts require `FIREBLOCKS_API_KEY`, `FIREBLOCKS_SECRET_KEY_PATH`, and `FIREBLOCKS_BASE_PATH` to be set in `.env`.

---

## 9. Typical full deployment sequence

```
1.  cargo build --target wasm32v1-none --release      # from repo root
2.  cp .env.example .env && fill in core variables
3.  npx ts-node src/deploy/core_deployer.ts           # deploy core
4.  npx ts-node src/validation/core-setup.ts          # verify
5.  Grant DEFAULT_ADMIN_ROLE and UPGRADER_ROLE to Fireblocks vaults (grant-role.ts)
6.  Fireblocks revokes deployer DEFAULT_ADMIN_ROLE (revoke-role.ts)
---
7.  Fill asset variables in .env
8.  npx ts-node src/deploy/asset_deployer.ts          # deploy asset
9.  Grant ISSUER_ROLE on YLD Token → Asset Issuer address (grant-role.ts)
10
```

. Validate asset config via fetch_asset_data 11. Repeat steps 7-10 for each additional asset

```

See `../STBL_Deployment_Runbook.md` for the full key management and role handover procedure.

---

## 10. Environment variable reference

Full list of supported `.env` variables — copy from `.env.example`:

```

SOURCE_SECRET= # Deployer Stellar secret key
BOB_SECRET= # Secondary test key
BASE_PATH=../wasm32v1-none/release/
NETWORK=testnet # testnet | mainnet
DEPLOYMENT_FILE_PATH=./deployments.json
DEPLOYMENT_BACKUP_FILE=./deployments-backup.json
TAG=v0.1.1

YLD_BASE_URI=https://stbl-yld-uri.com/

# Asset config

ASSET_ID=
ASSET_NAME=
ASSET_DESCRIPTION=
ASSET_TYPE=
CONTRACT_TYPE=

# Collateral token — set TOKEN_ADDRESS to reuse the real, already-deployed

# collateral asset (we never deploy it ourselves); leave empty only for

# dev/testnet to deploy a throwaway token from the fields below

TOKEN_ADDRESS=
TOKEN_NAME=
TOKEN_SYMBOL=
TOKEN_DECIMALS=

# Oracle — set ORACLE_ADDRESS to reuse an oracle already deployed for this

# RWA price feed; leave empty to deploy a new USDY Oracle from the fields below

ORACLE_ADDRESS=
ORACLE_PRICE_DECIMALS=
ORACLE_PRICE_THRESHOLD=
ASSET_PRICE=
USDY_MAX_DEVIATION_BPS=500
USDY_MAX_AGE_SECONDS=604800

# Fees (basis points ÷ 10,000)

DEPOSIT_FEE=
WITHDRAW_FEE=
INSURANCE_FEE=
YIELD_FEE=

# Asset parameters

HAIR_CUT=
LIMIT=
DURATION=
YIELD_DURATION=

# Airtable (optional sync)

AIRTABLE_API_KEY=
AIRTABLE_BASE_ID=
AIRTABLE_CONTRACTS_TABLE_ID=
AIRTABLE_TABLE_NAME=
AIRTABLE_ASSET_TABLE_ID=

# Fireblocks

FIREBLOCKS_API_KEY=
FIREBLOCKS_SECRET_KEY_PATH=
FIREBLOCKS_SIGNER_API_KEY=
FIREBLOCKS_SIGNER_SECRET_KEY_PATH=
FIREBLOCKS_ADMIN_API_KEY=
FIREBLOCKS_ADMIN_SECRET_KEY_PATH=
FIREBLOCKS_BASE_PATH=

````

---

---

# CLI Guide

All scripts are also available through a single CLI entry point using Bun.

## Setup

```sh
bun install
````

## Usage

```sh
bun run cli <group> <command> [flags]
```

Run `--help` at any level:

```sh
bun run cli --help
bun run cli deploy --help
bun run cli deploy asset --help
```

### Groups

| Group            | What it covers                                                            |
| ---------------- | ------------------------------------------------------------------------- |
| `deploy`         | Deploy core contracts, asset stacks, upgrader, upgrade existing contracts |
| `access-control` | Grant, revoke, and check roles                                            |
| `execution`      | Distribute yield, withdraw fees, withdraw positions, mint tokens          |
| `emergency`      | Pause/unpause, disable/enable assets, emergency stop, emergency withdraw  |
| `query`          | Read on-chain state — no wallet required                                  |

## Additional env vars for the CLI

| Variable         | Default          | Description                                                  |
| ---------------- | ---------------- | ------------------------------------------------------------ |
| `SOURCE_ACCOUNT` | Network fallback | Public key for readonly queries — `SOURCE_SECRET` not needed |

> **Query commands do not require `SOURCE_SECRET`.** They use a public key for RPC simulation only.

## Mainnet contract addresses

Defined in `mainnet.deployments.json`. Also present in `deployments.json` under tag `mainnet`.

### Core

| Contract | Address                                                    |
| -------- | ---------------------------------------------------------- |
| USST     | `CBZ4DCE7PYMUTOAKKUTRSUPT3FJFVOWCSKWUM5A72D6SAVMUJE5JN2PJ` |
| YLD      | `CA7AG25C72ZNHBKYJEGZ4GDZJO3A5OH4CT7ICBN6SE3HS43W4E4S4AGO` |
| Register | `CBFFLSKTIQIHFJTVEFZ2NF2ZNF2IPXUDOPUGLC4PUPMRUAFPABTSBRAJ` |
| Core     | `CBPPOZ56UGLPIF6TGJZUA6LM7OEWQUVMX2SGAV3ZT5EOXRGSXR3CKQM7` |

### Asset 1 — USDY (Ondo U.S. Dollar Yield)

| Contract          | Address                                                    |
| ----------------- | ---------------------------------------------------------- |
| Issuer            | `CD2HWOVQFUABQEMEI3X4AT2GJUWRRYYBT76O3NWJY5BHCJ3MOLZA35VC` |
| RWA Oracle        | `CAFLYLGCR6PSG2OR2O7GIQSXTMYIX4SM575EDIZA5HCNNVCCLYJSDXO7` |
| Oracle            | `CA2MXWMZPB2G5HHKPN47L4JI7IYWBFXZ66L4OO2EMXD3W2MKCMF6AVNM` |
| Yield Distributor | `CATOPAHXKSGLQ4RL37AP2I5SNPCAQ6Q5XMTHD5WQF27CUDHRYGBQV6FD` |

## Common commands

### Query on-chain state (no wallet needed)

```sh
NETWORK=mainnet TAG=mainnet bun run cli query registry-info
```

### Grant a role

```sh
NETWORK=mainnet TAG=mainnet \
  bun run cli access-control grant-role \
  -c RegisterContract \
  -r REGISTER_ROLE

# To a specific address
bun run cli access-control grant-role \
  -c UsstToken YldToken \
  -r MINTER_ROLE \
  -a GABCD...
```

### Revoke a role

```sh
bun run cli access-control revoke-role \
  -c UsstToken \
  -r MINTER_ROLE \
  -a GABCD...
```

### Check roles

```sh
bun run cli access-control has-role \
  -c CoreContract RegisterContract \
  -r DEFAULT_ADMIN_ROLE MINTER_ROLE
```

### Distribute yield

```sh
NETWORK=mainnet TAG=mainnet \
  bun run cli execution distribute-yield \
  -i 1 \
  -m 1000000000
```

### Withdraw fees

```sh
# All issuers
NETWORK=mainnet TAG=mainnet bun run cli execution withdraw-fees

# Single asset
bun run cli execution withdraw-fees -i 1
```

### Pause / unpause

```sh
NETWORK=mainnet TAG=mainnet bun run cli emergency pause
NETWORK=mainnet TAG=mainnet bun run cli emergency unpause
```

### Disable / enable an asset

```sh
bun run cli emergency disable-asset -i 1
bun run cli emergency enable-asset  -i 1
```

### Emergency stop (irreversible)

```sh
bun run cli emergency emergency-stop -i 1

# Then drain each position
bun run cli emergency emergency-withdraw -i 1 -t <token_id>
```

## Deploy commands

### Core contracts

```sh
NETWORK=testnet TAG=indexing1 \
  bun run cli deploy core \
  -b ../target/wasm32v1-none/release
```

### New asset

```sh
# Production — reuse existing token and oracle
NETWORK=mainnet TAG=mainnet \
  bun run cli deploy asset \
  -b ../target/wasm32v1-none/release \
  --asset-name "USDY" \
  --asset-description "Ondo U.S. Dollar Yield" \
  --asset-type 1 \
  --contract-type 1 \
  --token-address CD2HWOV... \
  --oracle-address CAFLYLG...

# Testnet — deploy a fresh token
NETWORK=testnet TAG=indexing1 \
  bun run cli deploy asset \
  -b ../target/wasm32v1-none/release \
  --asset-name "USDY" \
  --asset-description "Ondo U.S. Dollar Yield" \
  --asset-type 1 \
  --contract-type 1 \
  --token-name "USDY" \
  --token-symbol "USDY" \
  --token-decimals 6
```

### Upgrader

```sh
NETWORK=mainnet TAG=mainnet \
  bun run cli deploy upgrader \
  -b ../target/wasm32v1-none/release
```

### Upgrade a contract

```sh
NETWORK=mainnet TAG=mainnet \
  bun run cli deploy upgrade-contract \
  -b ../target/wasm32v1-none/release \
  -c RegisterContract \
  -w register.wasm
```

## Typical CLI deployment sequence

```
1. cargo build --target wasm32v1-none --release

2. bun run cli deploy core -b ../target/...

3. bun run cli query registry-info

4. bun run cli access-control grant-role \
     -c RegisterContract CoreContract UsstToken YldToken \
     -r DEFAULT_ADMIN_ROLE \
     -a <multisig_address>

5. bun run cli access-control revoke-role \
     -c RegisterContract CoreContract UsstToken YldToken \
     -r DEFAULT_ADMIN_ROLE \
     -a <deployer_address>

6. bun run cli deploy asset -b ../target/... \
     --asset-name ... --token-address ... ...

7. bun run cli access-control grant-role \
     -c YldToken -r ISSUER_ROLE \
     -a <issuer_contract_address>

8. bun run cli query registry-info
```

## Fireblocks

Set `SOURCE_SECRET=fireblocks` to route signing through Fireblocks. Requires:

```
FIREBLOCKS_ADMIN_API_KEY=
FIREBLOCKS_ADMIN_SECRET_KEY_PATH=   # path to the .pem key file
VAULT_ID=
```
