#!/bin/bash

set -e

# ── Config ────────────────────────────────────────────────────────────────────
OPTIMIZE=${1:-"--optimize"}   # pass --no-optimize to skip for dev builds
# Extra flags for `stellar contract build`, e.g. EXTRA_BUILD_ARGS="--meta source_repo=github:org/repo"
EXTRA_BUILD_ARGS=${EXTRA_BUILD_ARGS:-}
TARGET_DIR="CARGO_TARGET_DIR=./"

# ── Contracts ─────────────────────────────────────────────────────────────────
CONTRACTS=(
    "register"
    "stbl-core"
    "stbl-token"
    "usst-token"
    "yld-token"
    "yld-splitter"
    "asset-issuer"
    "airdrop-asset-issuer"
    "asset-oracle"
    "asset-yield-distributor"
    "contracts-upgrader"
    "usdy-rwa-oracle"
)

# Mock contracts — built separately, no optimize
MOCK_CONTRACTS=(
    "rwa-oracle"
)

# ── Build ─────────────────────────────────────────────────────────────────────
echo "🔨 Building contracts (optimize=$OPTIMIZE)"
echo "================================================"

TOTAL=${#CONTRACTS[@]}
COUNT=0
FAILED=()

for CONTRACT in "${CONTRACTS[@]}"; do
    COUNT=$((COUNT + 1))
    echo ""
    echo "[$COUNT/$TOTAL] Building: $CONTRACT"

    if eval "$TARGET_DIR stellar contract build --package $CONTRACT $OPTIMIZE $EXTRA_BUILD_ARGS"; then
        echo "✅ $CONTRACT"
    else
        echo "❌ $CONTRACT FAILED"
        FAILED+=("$CONTRACT")
    fi
done


# ── Summary ───────────────────────────────────────────────────────────────────
echo ""
echo "================================================"
if [ ${#FAILED[@]} -eq 0 ]; then
    echo "✅ All contracts built successfully"
else
    echo "❌ Failed contracts:"
    for F in "${FAILED[@]}"; do
        echo "   - $F"
    done
    exit 1
fi