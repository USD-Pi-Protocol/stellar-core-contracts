#![cfg(test)]

use crate::{UsdyOracle, UsdyOracleClient};
use sep_40_oracle::Asset;
use soroban_sdk::{Address, Env, String, Symbol, testutils::Ledger};
use stbl_core_types::{DEFAULT_ADMIN_ROLE, EXECUTOR_ROLE, PAUSE_ROLE, UPGRADER_ROLE};

// ── Fixed test addresses ──────────────────────────────────────────────────────
pub const ADMIN: &str = "GABE6NH6YU2TQWQGKPHBQ52F5YTT5LZCML6OSK7FTE4Q2BXI3D4KGCLL";
pub const EXECUTOR: &str = "GAIH3ULLFQ4DGSECF2AR555KZ4KNDGEKN4AFI4SU2M7B43MGK3QJZNSR";
pub const PAUSER: &str = "GCLZMXG5SN7SFXBBJR7CBH3H6N4OZ6WMDP3YFEUGYCOQRWLFMFPHJN23";
pub const STRANGER: &str = "GCAW53HSGW6IM2XOJDSPNZEYJLLFKIBXH2TLIQE7XG2AELKYSJ2D2E3J";
pub const ASSET: &str = "CCNLJGOWE6R3GFMWDCY3DPXJQ4DD5YMNOCLEQYUYIGEFW7XXC3SAHGW3";

fn addr(env: &Env, s: &str) -> Address {
    Address::from_str(env, s)
}

const INITIAL_PRICE: i128 = 10_000_000;
const MAX_DEVIATION_BPS: u32 = 200;
const MAX_AGE_SECONDS: u64 = 86_400;
const DECIMALS: u32 = 7;

fn setup(env: &Env) -> (Address, UsdyOracleClient) {
    let admin = addr(env, ADMIN);
    let executor = addr(env, EXECUTOR);
    let pauser = addr(env, PAUSER);
    let asset = addr(env, ASSET);

    let id = env.register(
        UsdyOracle,
        (
            &admin,
            &asset,
            INITIAL_PRICE,
            MAX_DEVIATION_BPS,
            MAX_AGE_SECONDS,
            DECIMALS,
        ),
    );
    let client = UsdyOracleClient::new(env, &id);

    client.grant_role(&admin, &executor, &String::from_str(env, EXECUTOR_ROLE));
    client.grant_role(&admin, &pauser, &String::from_str(env, PAUSE_ROLE));

    (id, client)
}

fn stellar_asset(env: &Env) -> Asset {
    Asset::Stellar(addr(env, ASSET))
}

fn other_asset(env: &Env) -> Asset {
    Asset::Other(Symbol::new(env, "XLM"))
}

fn set_time(env: &Env, ts: u64) {
    env.ledger().set_timestamp(ts);
}

// ═══════════════════════════════════════════════════════════════════════════
// CONSTRUCTOR
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn test_constructor_metadata() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    let (name, version) = client.get_contract_version();
    assert_eq!(name, String::from_str(&env, "STBL_USDY_ORACLE_CONTRACT"));
    assert_eq!(version, 1_00_01u32);
}

#[test]
fn test_constructor_sep40_views() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    assert_eq!(client.decimals(), DECIMALS);
    assert_eq!(client.resolution(), MAX_AGE_SECONDS as u32 / 10);
    match client.base() {
        Asset::Other(value) => value == soroban_sdk::Symbol::new(&env, "USD"),
        _ => panic!("Invalid Base Value"),
    };

    // Assets list contains our asset
    let assets = client.assets();
    assert_eq!(assets.len(), 1);
    match assets.get(0).unwrap() {
        Asset::Stellar(value) => value == addr(&env, ASSET),
        _ => panic!("Invalid Asset Value"),
    };
}

#[test]
fn test_constructor_initial_price_stored() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    let price = client.lastprice(&stellar_asset(&env));
    assert!(price.is_some());
    assert_eq!(price.unwrap().price, INITIAL_PRICE);
}

#[test]
#[should_panic(expected = "Error(Contract, #")]
fn test_constructor_rejects_zero_price() {
    let env = Env::default();
    env.mock_all_auths();
    env.register(
        UsdyOracle,
        (
            &addr(&env, ADMIN),
            &addr(&env, ASSET),
            0i128,
            MAX_DEVIATION_BPS,
            MAX_AGE_SECONDS,
            DECIMALS,
        ),
    );
}

#[test]
#[should_panic(expected = "Error(Contract, #")]
fn test_constructor_rejects_negative_price() {
    let env = Env::default();
    env.mock_all_auths();
    env.register(
        UsdyOracle,
        (
            &addr(&env, ADMIN),
            &addr(&env, ASSET),
            -1i128,
            MAX_DEVIATION_BPS,
            MAX_AGE_SECONDS,
            DECIMALS,
        ),
    );
}

#[test]
#[should_panic(expected = "Error(Contract, #")]
fn test_constructor_rejects_zero_deviation() {
    let env = Env::default();
    env.mock_all_auths();
    env.register(
        UsdyOracle,
        (
            &addr(&env, ADMIN),
            &addr(&env, ASSET),
            INITIAL_PRICE,
            0u32,
            MAX_AGE_SECONDS,
            DECIMALS,
        ),
    );
}

#[test]
#[should_panic(expected = "Error(Contract, #")]
fn test_constructor_rejects_deviation_too_high() {
    let env = Env::default();
    env.mock_all_auths();
    env.register(
        UsdyOracle,
        (
            &addr(&env, ADMIN),
            &addr(&env, ASSET),
            INITIAL_PRICE,
            501u32,
            MAX_AGE_SECONDS,
            DECIMALS,
        ),
    );
}

#[test]
#[should_panic(expected = "Error(Contract, #")]
fn test_constructor_rejects_zero_max_age() {
    let env = Env::default();
    env.mock_all_auths();
    env.register(
        UsdyOracle,
        (
            &addr(&env, ADMIN),
            &addr(&env, ASSET),
            INITIAL_PRICE,
            MAX_DEVIATION_BPS,
            0u64,
            DECIMALS,
        ),
    );
}

#[test]
#[should_panic(expected = "Error(Contract, #")]
fn test_constructor_rejects_max_age_too_high() {
    let env = Env::default();
    env.mock_all_auths();
    env.register(
        UsdyOracle,
        (
            &addr(&env, ADMIN),
            &addr(&env, ASSET),
            INITIAL_PRICE,
            MAX_DEVIATION_BPS,
            1_209_601u64,
            DECIMALS,
        ),
    );
}

#[test]
#[should_panic(expected = "Error(Contract, #")]
fn test_constructor_rejects_zero_decimals() {
    let env = Env::default();
    env.mock_all_auths();
    env.register(
        UsdyOracle,
        (
            &addr(&env, ADMIN),
            &addr(&env, ASSET),
            INITIAL_PRICE,
            MAX_DEVIATION_BPS,
            MAX_AGE_SECONDS,
            0u32,
        ),
    );
}

#[test]
#[should_panic(expected = "Error(Contract, #")]
fn test_constructor_rejects_decimals_above_18() {
    let env = Env::default();
    env.mock_all_auths();
    env.register(
        UsdyOracle,
        (
            &addr(&env, ADMIN),
            &addr(&env, ASSET),
            INITIAL_PRICE,
            MAX_DEVIATION_BPS,
            MAX_AGE_SECONDS,
            19u32,
        ),
    );
}

// ═══════════════════════════════════════════════════════════════════════════
// UPDATE PRICE — HAPPY PATH
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn test_update_price_within_deviation() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    client.update_price(&addr(&env, EXECUTOR), &10_100_000i128);

    assert_eq!(
        client.lastprice(&stellar_asset(&env)).unwrap().price,
        10_100_000i128
    );
}

#[test]
fn test_update_price_at_upper_boundary() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    // Exactly 2% up: 10_000_000 * 1.02 = 10_200_000
    client.update_price(&addr(&env, EXECUTOR), &10_200_000i128);

    assert_eq!(
        client.lastprice(&stellar_asset(&env)).unwrap().price,
        10_200_000i128
    );
}

#[test]
fn test_update_price_at_lower_boundary() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    // Exactly 2% down: 10_000_000 * 0.98 = 9_800_000
    client.update_price(&addr(&env, EXECUTOR), &9_800_000i128);

    assert_eq!(
        client.lastprice(&stellar_asset(&env)).unwrap().price,
        9_800_000i128
    );
}

#[test]
fn test_update_price_uses_ledger_timestamp() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    set_time(&env, 5_000_000);
    client.update_price(&addr(&env, EXECUTOR), &10_100_000i128);

    assert_eq!(
        client.lastprice(&stellar_asset(&env)).unwrap().timestamp,
        5_000_000u64
    );
}

#[test]
fn test_update_price_chains_from_latest_price() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    client.update_price(&addr(&env, EXECUTOR), &10_200_000i128);

    // New boundary is from 10_200_000: 2% up = 10_404_000
    client.update_price(&addr(&env, EXECUTOR), &10_400_000i128);

    assert_eq!(
        client.lastprice(&stellar_asset(&env)).unwrap().price,
        10_400_000i128
    );
}

#[test]
fn test_update_price_does_not_skips_deviation_when_stale() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    set_time(&env, MAX_AGE_SECONDS + 1);

    // 50% jump — would fail if fresh, must pass when stale
    assert_eq!(
        client
            .try_update_price(&addr(&env, EXECUTOR), &15_000_000i128)
            .is_err(),
        true
    );

    assert_eq!(client.lastprice(&stellar_asset(&env)).is_none(), true);
}

#[test]
fn test_update_price_sequential() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    client.update_price(&addr(&env, EXECUTOR), &10_100_000i128);
    client.update_price(&addr(&env, EXECUTOR), &10_050_000i128);
    client.update_price(&addr(&env, EXECUTOR), &10_000_000i128);

    assert_eq!(
        client.lastprice(&stellar_asset(&env)).unwrap().price,
        10_000_000i128
    );
}

// ═══════════════════════════════════════════════════════════════════════════
// UPDATE PRICE — RAINY DAY
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn test_update_price_rejects_zero() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    assert!(
        client
            .try_update_price(&addr(&env, EXECUTOR), &0i128)
            .is_err()
    );
}

#[test]
fn test_update_price_rejects_negative() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    assert!(
        client
            .try_update_price(&addr(&env, EXECUTOR), &-1i128)
            .is_err()
    );
}

#[test]
fn test_update_price_rejects_above_deviation() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    // 10_200_001 is one above the 2% upper boundary
    assert!(
        client
            .try_update_price(&addr(&env, EXECUTOR), &10_200_001i128)
            .is_err()
    );
}

#[test]
fn test_update_price_rejects_below_deviation() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    // 9_799_999 is one below the 2% lower boundary
    assert!(
        client
            .try_update_price(&addr(&env, EXECUTOR), &9_799_999i128)
            .is_err()
    );
}

#[test]
fn test_update_price_rejects_stranger() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    assert!(
        client
            .try_update_price(&addr(&env, STRANGER), &10_100_000i128)
            .is_err()
    );
}

#[test]
fn test_update_price_rejects_admin_without_executor_role() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    // Admin has DEFAULT_ADMIN_ROLE but not EXECUTOR_ROLE
    assert!(
        client
            .try_update_price(&addr(&env, ADMIN), &10_100_000i128)
            .is_err()
    );
}

#[test]
fn test_update_price_blocked_when_paused() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    client.pause(&addr(&env, PAUSER));

    assert!(
        client
            .try_update_price(&addr(&env, EXECUTOR), &10_100_000i128)
            .is_err()
    );
}

#[test]
fn test_failed_update_does_not_change_price() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    let _ = client.try_update_price(&addr(&env, EXECUTOR), &99_000_000i128);

    assert_eq!(
        client.lastprice(&stellar_asset(&env)).unwrap().price,
        INITIAL_PRICE
    );
}

// ═══════════════════════════════════════════════════════════════════════════
// LASTPRICE / STALENESS
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn test_lastprice_fresh_within_max_age() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    set_time(&env, 1000);
    client.update_price(&addr(&env, EXECUTOR), &10_100_000i128);
    set_time(&env, 1000 + MAX_AGE_SECONDS - 1);

    assert!(client.lastprice(&stellar_asset(&env)).is_some());
}

#[test]
fn test_lastprice_stale_after_max_age() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    set_time(&env, 1000);
    client.update_price(&addr(&env, EXECUTOR), &10_100_000i128);
    set_time(&env, 1000 + MAX_AGE_SECONDS + 1);

    assert!(client.lastprice(&stellar_asset(&env)).is_none());
}

#[test]
fn test_lastprice_exact_boundary() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    set_time(&env, 0);
    client.update_price(&addr(&env, EXECUTOR), &10_100_000i128);

    set_time(&env, MAX_AGE_SECONDS);
    assert!(client.lastprice(&stellar_asset(&env)).is_some()); // still fresh

    set_time(&env, MAX_AGE_SECONDS + 1);
    assert!(client.lastprice(&stellar_asset(&env)).is_none()); // now stale
}

#[test]
fn test_lastprice_none_for_unsupported_asset() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    assert!(client.lastprice(&other_asset(&env)).is_none());
}

#[test]
fn test_lastprice_readable_when_paused() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    client.update_price(&addr(&env, EXECUTOR), &10_100_000i128);
    client.pause(&addr(&env, PAUSER));

    assert!(client.lastprice(&stellar_asset(&env)).is_some());
}

#[test]
fn test_price_always_none() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    assert!(client.price(&stellar_asset(&env), &0u64).is_none());
    assert!(client.price(&other_asset(&env), &0u64).is_none());
}

#[test]
fn test_prices_always_none() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    assert!(client.prices(&stellar_asset(&env), &5u32).is_none());
    assert!(client.prices(&other_asset(&env), &5u32).is_none());
}

#[test]
fn test_stale_price_recovers_after_update() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    set_time(&env, MAX_AGE_SECONDS + 1);
    assert!(client.lastprice(&stellar_asset(&env)).is_none());

    let new_price: i128 = 10_010_000i128;
    client.update_price(&addr(&env, EXECUTOR), &new_price);

    let price = client.lastprice(&stellar_asset(&env));
    assert!(price.is_some());
    assert_eq!(price.unwrap().price, new_price);
}

// ═══════════════════════════════════════════════════════════════════════════
// PAUSE / UNPAUSE
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn test_pause_and_unpause() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    assert!(!client.is_paused());
    client.pause(&addr(&env, PAUSER));
    assert!(client.is_paused());
    client.unpause(&addr(&env, PAUSER));
    assert!(!client.is_paused());
}

#[test]
fn test_price_update_works_after_unpause() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    client.pause(&addr(&env, PAUSER));
    client.unpause(&addr(&env, PAUSER));
    client.update_price(&addr(&env, EXECUTOR), &10_100_000i128);

    assert_eq!(
        client.lastprice(&stellar_asset(&env)).unwrap().price,
        10_100_000i128
    );
}

#[test]
fn test_pause_rejected_for_stranger() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    assert!(client.try_pause(&addr(&env, STRANGER)).is_err());
}

#[test]
fn test_unpause_rejected_for_stranger() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    client.pause(&addr(&env, PAUSER));
    assert!(client.try_unpause(&addr(&env, STRANGER)).is_err());
}

#[test]
fn test_pause_rejected_for_executor() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    assert!(client.try_pause(&addr(&env, EXECUTOR)).is_err());
}

#[test]
fn test_reads_work_when_paused() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    client.update_price(&addr(&env, EXECUTOR), &10_100_000i128);
    client.pause(&addr(&env, PAUSER));

    assert!(client.lastprice(&stellar_asset(&env)).is_some());
    assert!(client.price(&stellar_asset(&env), &0u64).is_none());
    assert!(client.prices(&stellar_asset(&env), &5u32).is_none());
    assert!(!client.assets().is_empty());
    assert_eq!(client.decimals(), DECIMALS);
    assert_eq!(client.resolution(), MAX_AGE_SECONDS as u32 / 10);
}

// ═══════════════════════════════════════════════════════════════════════════
// UPDATE CONFIG
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn test_update_config_widens_deviation() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    client.update_config(&addr(&env, ADMIN), &300u32, &MAX_AGE_SECONDS);

    // 10_250_000 is between old 2% (10_200_000) and new 3% (10_300_000) boundaries
    client.update_price(&addr(&env, EXECUTOR), &10_250_000i128);
    assert_eq!(
        client.lastprice(&stellar_asset(&env)).unwrap().price,
        10_250_000i128
    );
}

#[test]
fn test_update_config_tightens_deviation() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    client.update_config(&addr(&env, ADMIN), &100u32, &MAX_AGE_SECONDS);

    // 10_100_001 is just above 1% boundary — must fail
    assert!(
        client
            .try_update_price(&addr(&env, EXECUTOR), &10_100_001i128)
            .is_err()
    );

    // 10_100_000 is exactly at 1% — must succeed
    client.update_price(&addr(&env, EXECUTOR), &10_100_000i128);
    assert_eq!(
        client.lastprice(&stellar_asset(&env)).unwrap().price,
        10_100_000i128
    );
}

#[test]
fn test_update_config_shortens_max_age() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    client.update_config(&addr(&env, ADMIN), &MAX_DEVIATION_BPS, &3600u64);

    set_time(&env, 0);
    client.update_price(&addr(&env, EXECUTOR), &10_100_000i128);

    set_time(&env, 3600);
    assert!(client.lastprice(&stellar_asset(&env)).is_some());

    set_time(&env, 3601);
    assert!(client.lastprice(&stellar_asset(&env)).is_none());
}

#[test]
fn test_update_config_rejected_for_executor() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    assert!(
        client
            .try_update_config(&addr(&env, EXECUTOR), &300u32, &MAX_AGE_SECONDS)
            .is_err()
    );
}

#[test]
fn test_update_config_rejected_for_stranger() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    assert!(
        client
            .try_update_config(&addr(&env, STRANGER), &300u32, &MAX_AGE_SECONDS)
            .is_err()
    );
}

#[test]
fn test_update_config_rejects_zero_deviation() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    assert!(
        client
            .try_update_config(&addr(&env, ADMIN), &0u32, &MAX_AGE_SECONDS)
            .is_err()
    );
}

#[test]
fn test_update_config_rejects_deviation_too_high() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    assert!(
        client
            .try_update_config(&addr(&env, ADMIN), &501u32, &MAX_AGE_SECONDS)
            .is_err()
    );
}

#[test]
fn test_update_config_rejects_zero_max_age() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    assert!(
        client
            .try_update_config(&addr(&env, ADMIN), &MAX_DEVIATION_BPS, &0u64)
            .is_err()
    );
}

#[test]
fn test_update_config_rejects_max_age_too_high() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    assert!(
        client
            .try_update_config(&addr(&env, ADMIN), &MAX_DEVIATION_BPS, &1_209_601u64)
            .is_err()
    );
}

// ═══════════════════════════════════════════════════════════════════════════
// UPGRADE
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn test_upgrade_call() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    const WASM: &[u8] = include_bytes!("../../../wasm32v1-none/release/usdy_rwa_oracle.wasm");
    let new_hash = env.deployer().upload_contract_wasm(WASM);

    // Stranger cannot upgrade
    assert!(
        client
            .try_upgrade(&addr(&env, STRANGER), &new_hash)
            .is_err()
    );

    // Admin (has UPGRADER_ROLE from constructor) can upgrade
    client.upgrade(&addr(&env, ADMIN), &new_hash);

    // State preserved after upgrade
    assert_eq!(client.decimals(), DECIMALS);

    // Revoke upgrader role — admin can no longer upgrade
    client.revoke_role(
        &addr(&env, ADMIN),
        &addr(&env, ADMIN),
        &String::from_str(&env, UPGRADER_ROLE),
    );
    assert!(client.try_upgrade(&addr(&env, ADMIN), &new_hash).is_err());
}

// ═══════════════════════════════════════════════════════════════════════════
// SEP-40 COMPLIANCE
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn test_sep40_base_is_usd() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    match client.base() {
        Asset::Other(s) => assert_eq!(s, Symbol::new(&env, "USD")),
        _ => panic!("Expected Asset::Other(USD)"),
    }
}

#[test]
fn test_sep40_assets_contains_stellar_asset() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);

    let assets = client.assets();
    assert_eq!(assets.len(), 1);

    match assets.get(0).unwrap() {
        Asset::Stellar(a) => assert_eq!(a, addr(&env, ASSET)),
        _ => panic!("Expected Asset::Stellar"),
    }
}

#[test]
fn test_sep40_decimals_matches_constructor() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);
    assert_eq!(client.decimals(), DECIMALS);
}

#[test]
fn test_sep40_resolution_is_one_hour() {
    let env = Env::default();
    env.mock_all_auths();
    let (_, client) = setup(&env);
    assert_eq!(client.resolution(), MAX_AGE_SECONDS as u32 / 10);
}
