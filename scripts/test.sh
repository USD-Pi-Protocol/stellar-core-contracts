#!/bin/bash

set -e

cargo test --features test-contract -p access-control
cargo test --features test-contract -p pauser
cargo test --features test-contract -p register
cargo test --features test-contract -p peg-fee-manager
cargo test --features test-contract -p stbl-core
cargo test -p stbl-token
cargo test -p usst-token
cargo test -p yld-token
cargo test -p yld-splitter
cargo test -p asset-issuer
cargo test -p airdrop-asset-issuer
cargo test -p asset-oracle
cargo test -p usdy-rwa-oracle
cargo test -p asset-yield-distributor
cargo test -p integration-tests
