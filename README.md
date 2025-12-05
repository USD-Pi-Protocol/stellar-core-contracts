# STBL Protocol – Stellar Soroban Smart Contracts (v23.x)

This repository contains the STBL Protocol smart contracts built on Stellar Soroban 23.x, including multi-contract architecture, custom libraries, WASM build scripts, and integration tests.

## 🚀 Prerequisites

### Rust & Cargo Versions
```
Rust 1.88+
Cargo 1.88+
```

Check versions:
```sh
rustc --version
cargo --version
```


### Install Soroban Target

Required for Soroban v23+ contracts:
```
rustup target add wasm32v1-none
```


## ⭐ Install Stellar CLI

Install via Cargo:
```
cargo install stellar-cli
```
Verify:
```
stellar --version
```


## 📁 Project Structure

```
.
├── Cargo.toml                     # Workspace root
├── scripts/
│   ├── build.sh                   # Build WASM for all contracts
│   └── test.sh                    # Run unit + integration tests
├── contracts/
│   ├── register/                  # STBL Register contract
│   ├── core/                      # STBL Core contract
│   ├── stbl-token/                # STBL Governance Token contract
│   ├── usst-token/                # STBL USST Token contract
│   └── ...                        # Additional contracts
├── libraries/
│   ├── access-control/            # Custom RBAC library
│   ├── pauser/                    # Pause/unpause library
│   └── stbl-core-types/           # Shared structs/enums/errors
└── integration-tests/
    ├── src/test.rs                # Multi-contract integration tests
    └── Cargo.toml
```

All contract crates include:

crate-type = ["cdylib", "rlib"]

	•	cdylib → Required for WASM build
	•	rlib → Required for integration testing & imports


### 🔨 Building Contracts (WASM)

Build ALL contracts:
```
sh scripts/build.sh
```
WASM outputs go to:
```
wasm32v1-none/release/*.wasm
```
Build only one contract:
```
cargo build -p register --target wasm32v1-none --release
```


### 🧪 Running Tests

Run all unit + integration tests:
```
sh scripts/test.sh
```
Run tests per contract/library:
```
cargo test -p register
cargo test -p core
cargo test -p access-control
cargo test -p integration-tests
```


### 📦 Deployment Workflow (Stellar CLI)


```sh 
# 1. Upload WASM
stellar contract upload \
  --network testnet \
  --wasm target/wasm32v1-none/release/register.wasm

# 2. Deploy Contract Instance
stellar contract deploy \
  --network testnet \
  --wasm-hash <WASM_HASH>

# 3. Call Contract Functions
stellar contract invoke \
  --id <CONTRACT_ID> \
  --fn init \
  --arg <args...>
```

### 📚 Contracts Overview

#### Register Contract Handles:
<li>Asset creation + setup</li> 
<li>Fee configuration</li> 
<li>Balance limits</li>
<li>Role-based access control</li> 
<li>Storage of asset metadata</li> 
<li>Events for all updates</li> 


#### Core Contract Handles:
<li>Minting & burning (USST + YLD)</li> 
<li>Deposit validation</li> 
<li>Redemption lifecycle</li> 
<li>Cross-contract calls into Register</li> 
<li>Enforcement of issuer permissions</li> 

Libraries
<li>access-control/ → Custom role-based access control</li> 
<li>pauser/ → Pause/unpause mechanism</li> 
<li>stbl-core-types/ → Shared types, enums, asset definitions</li> 

<br>All are no_std compatible.


### 🛠 Useful Commands

```sh
# Compile one crate:
cargo build -p core --target wasm32v1-none --release

# Check public key:
stellar keys public-key mykey

# Invoke a function:
stellar contract invoke \
  --id <contract_id> \
  --fn set_core \
  --arg <Address>
```