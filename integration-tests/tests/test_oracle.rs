#![cfg(test)]

use asset_oracle::AssetOracleClient;
use soroban_sdk::{
    testutils::{Ledger, LedgerInfo},
    Address, BytesN, Env, String,
};
use stbl_core_types::EXECUTOR_ROLE;
use usdy_rwa_oracle::UsdyOracleClient;

pub const ADMIN: &str = "GABE6NH6YU2TQWQGKPHBQ52F5YTT5LZCML6OSK7FTE4Q2BXI3D4KGCLL";
pub const ASSET: &str = "CCNLJGOWE6R3GFMWDCY3DPXJQ4DD5YMNOCLEQYUYIGEFW7XXC3SAHGW3";
pub const UNAUTHORIZED_USER: &str = "GDFRU4RUDYDHREKKPVQ7YFQ7PB5RZC3I2K2NMHF4NXDVWGGFUGCNOIF5";

fn addr(env: &Env, value: &str) -> Address {
    Address::from_str(env, value)
}

fn setup(
    env: &Env,
    initial_price: i128,
    price_decimals: u32,
    price_threshold: u64,
) -> (Address, Address, UsdyOracleClient<'_>, AssetOracleClient<'_>) {
    let admin = addr(env, ADMIN);
    let asset = addr(env, ASSET);
    let usdy_oracle = env.register(
        usdy_rwa_oracle::UsdyOracle,
        (
            admin.clone(),
            asset.clone(),
            initial_price,
            500u32,
            price_threshold,
            price_decimals,
        ),
    );
    let usdy_client = UsdyOracleClient::new(env, &usdy_oracle);
    usdy_client.grant_role(&admin, &admin, &String::from_str(env, EXECUTOR_ROLE));

    let oracle = env.register(
        asset_oracle::AssetOracle,
        (admin.clone(), usdy_oracle, price_decimals, price_threshold),
    );
    let oracle_client = AssetOracleClient::new(env, &oracle);
    oracle_client.setup_asset(&admin, &asset);

    (admin, asset, usdy_client, oracle_client)
}

#[test]
fn test_oracle_config() {
    let env = Env::default();
    env.mock_all_auths();

    let (admin, _asset, usdy_client, oracle_client) = setup(&env, 1_000_000_000, 9, 60);

    assert_eq!(oracle_client.is_enabled(), true);
    assert_eq!(oracle_client.fetch_price_threshold(), 60);
    assert_eq!(oracle_client.get_price_decimals(), 9);
    assert_eq!(oracle_client.fetch_price(), 1_000_000_000);

    env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + 1,
        timestamp: env.ledger().timestamp() + 10,
        ..env.ledger().get()
    });
    usdy_client.update_price(&admin, &1_010_000_000);
    assert_eq!(oracle_client.fetch_price(), 1_010_000_000);

    oracle_client.set_price_threshold(&admin, &120);
    assert_eq!(oracle_client.fetch_price_threshold(), 120);
}

#[test]
#[should_panic(expected = "Error(Contract, #506)]")]
fn test_enable_flag_update() {
    let env = Env::default();
    env.mock_all_auths();

    let (admin, _asset, _usdy_client, oracle_client) = setup(&env, 1_000_000_000, 9, 60);
    assert_eq!(oracle_client.is_enabled(), true);
    oracle_client.enable_oracle(&admin);
}

#[test]
fn test_unauthorized_calls() {
    let env = Env::default();
    env.mock_all_auths();

    let (_admin, _asset, _usdy_client, oracle_client) = setup(&env, 1_000_000_000, 9, 60);
    let unauthorized_user = addr(&env, UNAUTHORIZED_USER);

    assert!(oracle_client
        .try_set_price_decimals(&unauthorized_user, &10)
        .is_err());
    assert!(oracle_client
        .try_set_price_threshold(&unauthorized_user, &10)
        .is_err());
    assert!(oracle_client
        .try_disable_oracle(&unauthorized_user)
        .is_err());
    assert!(oracle_client.try_enable_oracle(&unauthorized_user).is_err());

    let dummy_wasm = BytesN::from_array(&env, &[0; 32]);
    assert!(oracle_client
        .try_upgrade(&unauthorized_user, &dummy_wasm)
        .is_err());
}

#[test]
#[should_panic(expected = "Error(Contract, #501)]")]
fn test_price_calculation() {
    let env = Env::default();
    env.mock_all_auths();

    let (admin, _asset, usdy_client, oracle_client) = setup(&env, 1_000_000_000, 9, 60);

    let asset_amount: u128 = u128::pow(10, 22);
    let forward_price = oracle_client.fetch_forward_price(&asset_amount);
    assert_eq!(forward_price, asset_amount);

    env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + 1,
        timestamp: env.ledger().timestamp() + 5,
        ..env.ledger().get()
    });
    usdy_client.update_price(&admin, &1_010_000_000);
    assert_eq!(
        oracle_client.fetch_forward_price(&asset_amount),
        101 * u128::pow(10, 20)
    );

    let asset_amount_from_value = oracle_client.fetch_inverse_price(&forward_price);
    assert_eq!(asset_amount_from_value, 9_900_990_099_009_900_990_099);

    let big_num = u128::MAX;
    assert!(oracle_client.try_fetch_forward_price(&big_num).is_err());

    oracle_client.disable_oracle(&admin);
    assert!(oracle_client
        .try_fetch_forward_price(&asset_amount)
        .is_err());
    assert!(oracle_client
        .try_fetch_inverse_price(&forward_price)
        .is_err());
    oracle_client.fetch_price();
}

#[test]
#[should_panic(expected = "Error(Contract, #502)]")]
fn try_price_threshold() {
    let env = Env::default();
    env.mock_all_auths();

    let (_admin, _asset, _usdy_client, oracle_client) = setup(&env, 1_000_000_000, 9, 60);
    assert_eq!(oracle_client.fetch_price(), 1_000_000_000);

    env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + 60,
        timestamp: env.ledger().timestamp() + 60,
        ..env.ledger().get()
    });
    assert_eq!(oracle_client.fetch_price(), 1_000_000_000);

    env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + 1,
        timestamp: env.ledger().timestamp() + 1,
        ..env.ledger().get()
    });
    let _ = oracle_client.fetch_price();
}

#[test]
fn temp_storage_resets_on_new_ledger() {
    let env = Env::default();
    env.mock_all_auths();

    let (_admin, _asset, _usdy_client, oracle_client) = setup(&env, 1_000_000_000, 9, 60);

    assert_eq!(
        oracle_client.fetch_forward_price(&1_000_000_000u128),
        u128::pow(10, 9)
    );
    assert_eq!(oracle_client.get_cached_price(), u128::pow(10, 9));

    env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + 10,
        timestamp: env.ledger().timestamp() + 10,
        ..env.ledger().get()
    });
    assert_eq!(oracle_client.get_cached_price(), 0);
}
