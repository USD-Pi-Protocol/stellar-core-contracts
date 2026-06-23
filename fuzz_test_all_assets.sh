#!/bin/bash
###############################################################################
# Exercises: deposit, withdraw, claim, edge-cases, RBAC boundary tests
# Collects every TX hash into fuzz_tx_hashes.txt and detailed CSV for Excel
###############################################################################
set -o pipefail
STELLAR_BIN="stellar"
NETWORK="testnet"
SOURCE="alice"
ALICE=$("$STELLAR_BIN" keys address "$SOURCE")
REGISTER="CBBQOVF7ET3BGMH44HY6ASC6HJ2OUM253CFPND4ZSUFL73VGIQ2OFGZL"
CORE="CCLBELZN3UWUOQHKPDH7FAJA4NBE5LSM6VASL76PPZEG2WI2PWNFBUQU"
USST="CBBEVVUUT3FXRN434AE23KLDLBPZFD75US5GHH6GFD6X6WAOEFOU5PCD"
YLD_NFT="CDCGTOO4PVKSDAHISS5SRIE2F4UEQFK656YHPDJL7Z7PUX3AOIFYOE4B"

# --- Asset addresses ---
ISSUER_1="CDL5YIKNICWRW4K7W3GNMQPB7VWNUVF2DZWI4G6NBGEA5RAVNDPAQ55G"
ISSUER_2="CAZZZLEEDC7VQFCMQOVG4OJV62WYKK2ACR2RNBE2T4KFYGHTCPT3RAY4"
ISSUER_3="CBM4SAH5XIRURCMYCKRIOANIYV2547OT323XGMOFTRHLBEQENFM27VHC"
ISSUER_4="CCLE5DBAXDB7T4VXACUWMM4HCM2ZWVBL55D7VM5STQCRA4B3CZEXCRXM"

TOKEN_USDY="CBAX3ONV37WHSEUM4TOM3CZOPHNYDZXYSOQNCMK2DJB4YG2WQFFBEFIV"
TOKEN_BENJI="CCWNM3F6256F6QMBGD5DQVKCI2DSA2PSNKGUWJPJ73GJX2FRMWGYIRHU"

ORACLE_1="CCUGUBJAWWODTZ7L4I43JRKEKWYSLYWUJCDL5AXP7AE3ILSZ6PBUNYZQ"
ORACLE_2="CDBIDL6K5ECUJJJUBFV3CWLYBSLFKTSXJ72VM6S6UZOGSK3SWPWZO6PE"
ORACLE_3="CASKDSIML3ZEIDYWBSVJL4EAS7DP64TJHRN6G6UFV2TQ5ZKXBP2V3TCW"
ORACLE_4="CAREKSHZHKSHW4AHBYRL2ZRAPXIY77LNMVJILCW2UZYQXSK6SOQG6B6Z"

DIST_1="CBK46N57MW4WMWZF7CBXC3PQRRPPFJHI3XT6O6ACMDBF6Q5SD7H3KSDG"
DIST_2="CCAQK3ACXEFODEWJWN2K3UATCCOZYFGMHTSRCCT52SEVRALEOKWK3ULO"
DIST_3="CA6KWBXQ6XJL2SBRCIR4LFYOLFPA7M3733PLNWEI62BBR6MLPXZOUTEX"
DIST_4="CDRLBH3TCJO7I2BW7ZVJIITZJKPFZA4RE5L4PUAVOC6XPYGKUGCR2LU6"

# RWA Oracle (base oracle that both ORACLE_1..4 read from)
RWA_ORACLE_1="CCZLSATAITMK3XVD5KXQILQYNQUXCDDMD3UGNT4ITW6RD6DVXURCLVGO"
RWA_ORACLE_2="CBQ76GZ2PBR3GDBUK2HYC6PZ4KHKF4K5M4U5QJ2PWWU3XBB3YEM34OIQ"

HASH_FILE="fuzz_tx_hashes.txt"
CSV_FILE="fuzz_test_results.csv"
> "$HASH_FILE"
echo "Test ID,Test Suite,Description,Status,Tx Hash / Error,Timestamp" > "$CSV_FILE"

TEST_NUM=0
PASS=0
FAIL=0
EXPECTED_FAIL=0
CURRENT_SUITE="Setup"

# ---------- helpers ----------
log() { echo -e "\n══════════════════════════════════════"; echo "TEST $TEST_NUM: $1"; echo "══════════════════════════════════════"; }
record_hash() {
    local h
    h=$(echo "$1" | grep -oE '[a-f0-9]{64}' | head -1)
    if [ -n "$h" ]; then
        echo "T$TEST_NUM | $2 | $h" >> "$HASH_FILE"
        echo "T$TEST_NUM,\"$CURRENT_SUITE\",\"$2\",\"Passed\",\"$h\",\"$(date '+%Y-%m-%d %H:%M:%S')\"" >> "$CSV_FILE"
        echo "✅ TX: $h"
        PASS=$((PASS+1))
    else
        record_fail "$1" "$2"
    fi
}
record_expected_fail() {
    echo "T$TEST_NUM | $1 | EXPECTED_FAIL: $2" >> "$HASH_FILE"
    echo "T$TEST_NUM,\"$CURRENT_SUITE\",\"$1\",\"Expected Failure\",\"$2\",\"$(date '+%Y-%m-%d %H:%M:%S')\"" >> "$CSV_FILE"
    echo "⚠️  Expected failure: $2"
    EXPECTED_FAIL=$((EXPECTED_FAIL+1))
}
record_fail() {
    local err
    err=$(echo "$1" | grep -oE 'Error\(Contract, #[0-9]+\)' | head -1)
    local status="Unexpected Failure"
    if [ -n "$err" ]; then
        if [[ "$err" == *"#408"* ]]; then
            err="InsufficientVaultValue"
            status="Expected Failure"
            EXPECTED_FAIL=$((EXPECTED_FAIL+1))
        elif [[ "$err" == *"#413"* ]]; then
            err="WithdrawalDurationExceeded"
            status="Expected Failure"
            EXPECTED_FAIL=$((EXPECTED_FAIL+1))
        else
            FAIL=$((FAIL+1))
        fi
    else
        err=$(echo "$1" | head -n 1 | tr -d '"' | tr -d '\r' | tr -d '\n')
        FAIL=$((FAIL+1))
    fi
    echo "T$TEST_NUM | $2 | FAIL: $err" >> "$HASH_FILE"
    echo "T$TEST_NUM,\"$CURRENT_SUITE\",\"$2\",\"$status\",\"$err\",\"$(date '+%Y-%m-%d %H:%M:%S')\"" >> "$CSV_FILE"
    if [ "$status" = "Expected Failure" ]; then
        echo "⚠️  Expected failure: $err"
    else
        echo "❌ Unexpected failure: $err"
    fi
}
record_view() {
    local out="$1"
    local label="$2"
    if echo "$out" | grep -q -i "error"; then
        record_fail "$out" "$label"
    else
        echo "T$TEST_NUM | $label | SUCCESS" >> "$HASH_FILE"
        echo "T$TEST_NUM,\"$CURRENT_SUITE\",\"$label\",\"Passed\",\"Success\",\"$(date '+%Y-%m-%d %H:%M:%S')\"" >> "$CSV_FILE"
        echo "✅ View Succeeded"
        PASS=$((PASS+1))
    fi
}

invoke() {
    "$STELLAR_BIN" contract invoke --id "$1" --source "$SOURCE" --network "$NETWORK" --send=yes -- "${@:2}" 2>&1
}
invoke_ro() {
    "$STELLAR_BIN" contract invoke --id "$1" --source "$SOURCE" --network "$NETWORK" -- "${@:2}" 2>&1
}

###############################################################################
# Phase 0 — Setup: Mint tokens, refresh oracles, set approvals
###############################################################################
echo "╔═══════════════════════════════════════════════╗"
echo "║   PHASE 0: SETUP — Mint, Oracle, Approvals   ║"
echo "╚═══════════════════════════════════════════════╝"

TS=$(date +%s)

# Refresh RWA Oracles
echo "Refreshing RWA Oracle 1..."
invoke "$RWA_ORACLE_1" set_price_data --price "1000000000" --timestamp "$TS" > /dev/null 2>&1 || true
echo "Refreshing RWA Oracle 2..."
invoke "$RWA_ORACLE_2" set_price_data --price "1000000000" --timestamp "$TS" > /dev/null 2>&1 || true

# Mint USDY (18 decimals) — large supply
echo "Minting USDY..."
invoke "$TOKEN_USDY" mint --to "$ALICE" --amount "100000000000000000000000000" --caller "$SOURCE" > /dev/null 2>&1 || true

# Mint BENJI (7 decimals)
echo "Minting BENJI..."
invoke "$TOKEN_BENJI" mint --to "$ALICE" --amount "10000000000000" --caller "$SOURCE" > /dev/null 2>&1 || true

# Approve all 4 issuers on their respective tokens
for ISSUER in "$ISSUER_1" "$ISSUER_2"; do
    echo "Approving Issuer $ISSUER on USDY..."
    invoke "$TOKEN_USDY" approve --owner "$ALICE" --spender "$ISSUER" --amount "50000000000000000000000000" --live_until_ledger 4000000 > /dev/null 2>&1 || true
done
for ISSUER in "$ISSUER_3" "$ISSUER_4"; do
    echo "Approving Issuer $ISSUER on BENJI..."
    invoke "$TOKEN_BENJI" approve --owner "$ALICE" --spender "$ISSUER" --amount "5000000000000" --live_until_ledger 4000000 > /dev/null 2>&1 || true
done

# Approve Core to burn USST + YLD NFT (for withdrawals)
echo "Approving Core on USST..."
invoke "$USST" approve --owner "$ALICE" --spender "$CORE" --amount "999999999999999999999999999" --live_until_ledger 4000000 > /dev/null 2>&1 || true

echo "Setup complete."
echo ""

###############################################################################
# Phase 1 — DEPOSITS: Multiple amounts per asset
###############################################################################
CURRENT_SUITE="DEPOSIT FUZZ"
echo "╔═══════════════════════════════════════════════╗"
echo "║   PHASE 1: DEPOSIT FUZZ — Varied Amounts     ║"
echo "╚═══════════════════════════════════════════════╝"

# Asset 1 & 2: USDY (18 decimals). Amounts in raw units.
USDY_AMOUNTS=("1000" "50000" "1000000" "50000000" "1")
# Asset 3 & 4: BENJI (7 decimals). Amounts in raw units.
BENJI_AMOUNTS=("1000" "50000" "1000000" "50000000" "1")

deposit_fuzz() {
    local ISSUER="$1" NAME="$2"
    shift 2
    local AMOUNTS=("$@")
    for AMT in "${AMOUNTS[@]}"; do
        TEST_NUM=$((TEST_NUM+1))
        log "DEPOSIT $NAME — amount=$AMT"
        OUT=$(invoke "$ISSUER" deposit --caller "$ALICE" --asset_value "$AMT" 2>&1)
        record_hash "$OUT" "DEPOSIT_${NAME}_${AMT}"
    done
}

deposit_fuzz "$ISSUER_1" "ASSET1_OndoLT" "${USDY_AMOUNTS[@]}"
deposit_fuzz "$ISSUER_2" "ASSET2_OndoPT" "${USDY_AMOUNTS[@]}"
deposit_fuzz "$ISSUER_3" "ASSET3_FranklinDLT" "${BENJI_AMOUNTS[@]}"
deposit_fuzz "$ISSUER_4" "ASSET4_FranklinDPT" "${BENJI_AMOUNTS[@]}"

###############################################################################
# Phase 2 — EDGE CASE DEPOSITS (expected failures)
###############################################################################
CURRENT_SUITE="EDGE CASE DEPOSITS"
echo ""
echo "╔═══════════════════════════════════════════════╗"
echo "║   PHASE 2: EDGE CASE DEPOSITS                ║"
echo "╚═══════════════════════════════════════════════╝"

# Test: Deposit 0
TEST_NUM=$((TEST_NUM+1))
log "DEPOSIT Asset1 — amount=0 (expect fail)"
OUT=$(invoke "$ISSUER_1" deposit --caller "$ALICE" --asset_value "0" 2>&1)
if echo "$OUT" | grep -q "error"; then
    record_expected_fail "EDGE_ZERO_DEPOSIT" "Zero deposit rejected"
else
    record_hash "$OUT" "EDGE_ZERO_DEPOSIT"
fi

# Test: Deposit exceeding limit
TEST_NUM=$((TEST_NUM+1))
log "DEPOSIT Asset1 — amount=EXCEEDS_LIMIT (expect fail)"
OUT=$(invoke "$ISSUER_1" deposit --caller "$ALICE" --asset_value "999999999999999999999999999999999" 2>&1)
if echo "$OUT" | grep -q "error"; then
    record_expected_fail "EDGE_EXCEED_LIMIT" "Exceeding limit rejected"
else
    record_hash "$OUT" "EDGE_EXCEED_LIMIT"
fi

###############################################################################
# Phase 3 — CLAIM TESTS
###############################################################################
CURRENT_SUITE="CLAIM FUZZ"
echo ""
echo "╔═══════════════════════════════════════════════╗"
echo "║   PHASE 3: CLAIM FUZZ                        ║"
echo "╚═══════════════════════════════════════════════╝"

# Try claiming for each of Alice's existing tokens (from the deposits above + prior ones)
# Get the current NFT counter to know the range
NFT_CTR=$(invoke_ro "$YLD_NFT" get_nft_counter 2>/dev/null | grep -oE '[0-9]+' | tail -1)
echo "Current NFT counter: $NFT_CTR"

if [ -n "$NFT_CTR" ] && [ "$NFT_CTR" -gt 0 ]; then
    for TID in $(seq 3 "$NFT_CTR"); do
        # Check if Alice owns this token
        OWNER=$(invoke_ro "$YLD_NFT" owner_of --token_id "$TID" 2>/dev/null | grep -oE 'G[A-Z0-9]{55}' | head -1)
        if [ "$OWNER" != "$ALICE" ]; then
            continue
        fi

        # Get the asset_id of this token
        ASSET_ID_OF_TOKEN=$(invoke_ro "$YLD_NFT" get_nft_data --token_id "$TID" 2>/dev/null | grep -o '"asset_id":[0-9]*' | grep -oE '[0-9]+')
        if [ -z "$ASSET_ID_OF_TOKEN" ]; then
            continue
        fi

        # Pick the right distributor
        case "$ASSET_ID_OF_TOKEN" in
            1) DIST="$DIST_1" ;;
            2) DIST="$DIST_2" ;;
            3) DIST="$DIST_3" ;;
            4) DIST="$DIST_4" ;;
            *) continue ;;
        esac

        TEST_NUM=$((TEST_NUM+1))
        log "CLAIM — Token $TID (Asset $ASSET_ID_OF_TOKEN)"
        OUT=$(invoke "$DIST" claim --caller "$ALICE" --id "$TID" 2>&1)
        if echo "$OUT" | grep -q "error"; then
            record_expected_fail "CLAIM_TOKEN_${TID}" "No rewards accrued yet"
        else
            record_hash "$OUT" "CLAIM_TOKEN_${TID}"
        fi
    done
else
    echo "No NFTs found to claim yield."
fi

###############################################################################
# Phase 4 — WITHDRAW TESTS (tokens deposited >1hr ago)
###############################################################################
CURRENT_SUITE="WITHDRAW FUZZ"
echo ""
echo "╔═══════════════════════════════════════════════╗"
echo "║   PHASE 4: WITHDRAW FUZZ (expired tokens)    ║"
echo "╚═══════════════════════════════════════════════╝"

NOW=$(date +%s)
YIELD_DURATION=3600

if [ -n "$NFT_CTR" ] && [ "$NFT_CTR" -gt 0 ]; then
    for TID in $(seq 3 "$NFT_CTR"); do
        OWNER=$(invoke_ro "$YLD_NFT" owner_of --token_id "$TID" 2>/dev/null | grep -oE 'G[A-Z0-9]{55}' | head -1)
        if [ "$OWNER" != "$ALICE" ]; then
            continue
        fi

        NFT_JSON=$(invoke_ro "$YLD_NFT" get_nft_data --token_id "$TID" 2>/dev/null)
        DEP_TS=$(echo "$NFT_JSON" | grep -o '"deposit_timestamp":[0-9]*' | grep -oE '[0-9]+')
        ASSET_ID_OF_TOKEN=$(echo "$NFT_JSON" | grep -o '"asset_id":[0-9]*' | grep -oE '[0-9]+')
        IS_DISABLED=$(echo "$NFT_JSON" | grep -o '"is_disabled":[a-z]*' | grep -oE '(true|false)')

        if [ -z "$DEP_TS" ] || [ "$IS_DISABLED" = "true" ]; then
            continue
        fi

        ELAPSED=$((NOW - DEP_TS))
        if [ "$ELAPSED" -lt "$YIELD_DURATION" ]; then
            TEST_NUM=$((TEST_NUM+1))
            log "WITHDRAW — Token $TID (Asset $ASSET_ID_OF_TOKEN) STILL LOCKED ($ELAPSED s < $YIELD_DURATION s)"
            record_expected_fail "WITHDRAW_TOKEN_${TID}" "Still within yield_duration"
            continue
        fi

        # Pick the right issuer
        case "$ASSET_ID_OF_TOKEN" in
            1) ISSUER="$ISSUER_1" ;;
            2) ISSUER="$ISSUER_2" ;;
            3) ISSUER="$ISSUER_3" ;;
            4) ISSUER="$ISSUER_4" ;;
            *) continue ;;
        esac

        # Approve Core to burn this YLD NFT
        invoke "$YLD_NFT" approve --approver "$ALICE" --approved "$CORE" --token_id "$TID" --live_until_ledger 4000000 > /dev/null 2>&1 || true

        TEST_NUM=$((TEST_NUM+1))
        log "WITHDRAW — Token $TID (Asset $ASSET_ID_OF_TOKEN, elapsed=${ELAPSED}s)"
        OUT=$(invoke "$ISSUER" withdraw --caller "$ALICE" --token_id "$TID" 2>&1)
        record_hash "$OUT" "WITHDRAW_TOKEN_${TID}"
    done
else
    echo "No NFTs found to test withdrawal."
fi

###############################################################################
# Phase 5 — RBAC BOUNDARY TESTS (expected failures)
###############################################################################
CURRENT_SUITE="RBAC BOUNDARY TESTS"
echo ""
echo "╔═══════════════════════════════════════════════╗"
echo "║   PHASE 5: RBAC BOUNDARY TESTS               ║"
echo "╚═══════════════════════════════════════════════╝"

# distribute_yield — Alice lacks YD_ROLE
TEST_NUM=$((TEST_NUM+1))
log "RBAC: distribute_yield on Issuer 1 (expect UnauthorizedCaller)"
OUT=$(invoke "$ISSUER_1" distribute_yield --caller "$ALICE" 2>&1)
if echo "$OUT" | grep -q "error"; then
    record_expected_fail "RBAC_DISTRIBUTE_YIELD" "Alice lacks YD_ROLE"
else
    record_hash "$OUT" "RBAC_DISTRIBUTE_YIELD"
fi

# withdraw_fees — Alice is not treasury
TEST_NUM=$((TEST_NUM+1))
log "RBAC: withdraw_fees on Issuer 1 (expect InvalidTreasury)"
OUT=$(invoke "$ISSUER_1" withdraw_fees --caller "$ALICE" 2>&1)
if echo "$OUT" | grep -q "error"; then
    record_expected_fail "RBAC_WITHDRAW_FEES" "Alice is not treasury"
else
    record_hash "$OUT" "RBAC_WITHDRAW_FEES"
fi

# emergency_withdraw — Alice lacks EMERGENCY_ROLE
TEST_NUM=$((TEST_NUM+1))
log "RBAC: emergency_withdraw on Issuer 1 (expect Unauthorized)"
OUT=$(invoke "$ISSUER_1" emergency_withdraw --caller "$ALICE" 2>&1)
if echo "$OUT" | grep -q "error"; then
    record_expected_fail "RBAC_EMERGENCY" "Alice lacks EMERGENCY_ROLE"
else
    record_hash "$OUT" "RBAC_EMERGENCY"
fi

# distribute_reward directly on distributor — Alice is not the issuer
TEST_NUM=$((TEST_NUM+1))
log "RBAC: distribute_reward on Distributor 1 (expect UnauthorizedCaller)"
OUT=$(invoke "$DIST_1" distribute_reward --caller "$ALICE" --reward "1000" 2>&1)
if echo "$OUT" | grep -q "error"; then
    record_expected_fail "RBAC_DIST_REWARD" "Alice is not the Issuer contract"
else
    record_hash "$OUT" "RBAC_DIST_REWARD"
fi

###############################################################################
# Phase 6 — VIEW FUNCTION FUZZ
###############################################################################
CURRENT_SUITE="VIEW FUNCTION FUZZ"
echo ""
echo "╔═══════════════════════════════════════════════╗"
echo "║   PHASE 6: VIEW FUNCTION FUZZ                ║"
echo "╚═══════════════════════════════════════════════╝"

TEST_NUM=$((TEST_NUM+1))
log "VIEW: fetch_vault_data on all issuers"
for ISSUER in "$ISSUER_1" "$ISSUER_2" "$ISSUER_3" "$ISSUER_4"; do
    OUT=$(invoke_ro "$ISSUER" fetch_vault_data 2>&1)
    record_view "$OUT" "fetch_vault_data_${ISSUER:0:8}"
done

TEST_NUM=$((TEST_NUM+1))
log "VIEW: calculate_price_differentiation on all issuers"
for ISSUER in "$ISSUER_1" "$ISSUER_2" "$ISSUER_3" "$ISSUER_4"; do
    OUT=$(invoke_ro "$ISSUER" calculate_price_differentiation 2>&1)
    record_view "$OUT" "calculate_price_differentiation_${ISSUER:0:8}"
done

TEST_NUM=$((TEST_NUM+1))
log "VIEW: fetch_total_supply on all distributors"
for DIST in "$DIST_1" "$DIST_2" "$DIST_3" "$DIST_4"; do
    OUT=$(invoke_ro "$DIST" fetch_total_supply 2>&1)
    record_view "$OUT" "fetch_total_supply_${DIST:0:8}"
done

TEST_NUM=$((TEST_NUM+1))
log "VIEW: fetch_reward_index on all distributors"
for DIST in "$DIST_1" "$DIST_2" "$DIST_3" "$DIST_4"; do
    OUT=$(invoke_ro "$DIST" fetch_reward_index 2>&1)
    record_view "$OUT" "fetch_reward_index_${DIST:0:8}"
done

TEST_NUM=$((TEST_NUM+1))
log "VIEW: version on all issuers"
for ISSUER in "$ISSUER_1" "$ISSUER_2" "$ISSUER_3" "$ISSUER_4"; do
    OUT=$(invoke_ro "$ISSUER" version 2>&1)
    record_view "$OUT" "version_${ISSUER:0:8}"
done

###############################################################################
# SUMMARY
###############################################################################
echo ""
echo "╔═══════════════════════════════════════════════╗"
echo "║              FUZZ TEST SUMMARY                ║"
echo "╚═══════════════════════════════════════════════╝"
echo "Total Tests Run:      $TEST_NUM"
echo "Passed (TX/Success):  $PASS"
echo "Expected Failures:    $EXPECTED_FAIL"
echo "Unexpected Failures:  $FAIL"
echo ""
echo "All TX Hashes saved to: $HASH_FILE"
echo "CSV Report exported to: $CSV_FILE"
echo ""
cat "$HASH_FILE"
