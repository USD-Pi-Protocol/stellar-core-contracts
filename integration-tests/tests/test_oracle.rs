#![cfg(test)]

use soroban_sdk::{
    testutils::{Ledger, LedgerInfo},
    Address, BytesN, Env,
};
use stbl_core_interfaces::oracle::{AssetOracleClient, ExternalOracleClient};

pub const ADMIN: &str = "GABE6NH6YU2TQWQGKPHBQ52F5YTT5LZCML6OSK7FTE4Q2BXI3D4KGCLL";
pub const TREASURY: &str = "GAIH3ULLFQ4DGSECF2AR555KZ4KNDGEKN4AFI4SU2M7B43MGK3QJZNSR";
pub const ALICE: &str = "GCLZMXG5SN7SFXBBJR7CBH3H6N4OZ6WMDP3YFEUGYCOQRWLFMFPHJN23";
pub const BOB: &str = "GCAW53HSGW6IM2XOJDSPNZEYJLLFKIBXH2TLIQE7XG2AELKYSJ2D2E3J";
pub const UNAUTHORIZED_USER: &str = "GDFRU4RUDYDHREKKPVQ7YFQ7PB5RZC3I2K2NMHF4NXDVWGGFUGCNOIF5";

#[test]
fn test_oracle_config() {
    let env = Env::default();
    env.mock_all_auths(); // allow require_auth() checks in constructor/init

    // Prepare admin and token addresses
    let admin = Address::from_str(&env, ADMIN);
    let init_price_decimal: u32 = 1;
    let init_price_threshold: u64 = 1;

    let rwa_oracle = env.register(rwa_oracle::RwaOracle, (admin.clone(),));
    let rwa_oracle_client = ExternalOracleClient::new(&env, &rwa_oracle);
    rwa_oracle_client.set_price_data(&1000_000_000);
    let oracle = env.register(
        asset_oracle::AssetOracle,
        (
            admin.clone(),
            rwa_oracle.clone(),
            &init_price_decimal,
            &init_price_threshold,
        ),
    );
    let oracle_client = AssetOracleClient::new(&env, &oracle);
    assert_eq!(oracle_client.is_enabled(), true);
    assert_eq!(oracle_client.fetch_price_threshold(), init_price_threshold);
    assert_eq!(oracle_client.get_price_decimals(), init_price_decimal);
    oracle_client.set_price_decimals(&admin, &9);
    oracle_client.set_price_threshold(&admin, &60);

    assert_eq!(oracle_client.fetch_price_threshold(), 60);
    assert_eq!(oracle_client.get_price_decimals(), 9);
    assert_eq!(rwa_oracle_client.get_price_data(), (u128::pow(10, 9), 0));

    env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + 10,
        timestamp: env.ledger().timestamp() + 10,
        ..env.ledger().get()
    });

    assert_eq!(rwa_oracle_client.get_price_data(), (u128::pow(10, 9), 0));

    rwa_oracle_client.set_price_data(&1000_000_000);
    assert_eq!(rwa_oracle_client.get_price_data(), (u128::pow(10, 9), 10));
}

#[test]
#[should_panic(expected = "Oracle is already enabled")]
fn test_enable_flag_update() {
    let env = Env::default();
    env.mock_all_auths(); // allow require_auth() checks in constructor/init

    // Prepare admin and token addresses
    let admin = Address::from_str(&env, ADMIN);
    let init_price_decimal: u32 = 1;
    let init_price_threshold: u64 = 1;

    let rwa_oracle = env.register(rwa_oracle::RwaOracle, (admin.clone(),));
    let rwa_oracle_client = ExternalOracleClient::new(&env, &rwa_oracle);
    rwa_oracle_client.set_price_data(&1000_000_000);
    let oracle = env.register(
        asset_oracle::AssetOracle,
        (
            admin.clone(),
            rwa_oracle.clone(),
            &init_price_decimal,
            &init_price_threshold,
        ),
    );
    let oracle_client = AssetOracleClient::new(&env, &oracle);
    assert_eq!(oracle_client.is_enabled(), true);
    oracle_client.enable_oracle(&admin);
}

#[test]
fn test_unauthorized_calls() {
    let env = Env::default();
    env.mock_all_auths(); // allow require_auth() checks in constructor/init

    // Prepare admin and token addresses
    let admin = Address::from_str(&env, ADMIN);
    let init_price_decimal: u32 = 1;
    let init_price_threshold: u64 = 1;
    let unauthorized_user: Address = Address::from_str(&env, UNAUTHORIZED_USER);

    let rwa_oracle = env.register(rwa_oracle::RwaOracle, (admin.clone(),));
    let rwa_oracle_client = ExternalOracleClient::new(&env, &rwa_oracle);
    rwa_oracle_client.set_price_data(&1000_000_000);
    let oracle = env.register(
        asset_oracle::AssetOracle,
        (
            admin.clone(),
            rwa_oracle.clone(),
            &init_price_decimal,
            &init_price_threshold,
        ),
    );
    let oracle_client = AssetOracleClient::new(&env, &oracle);

    assert_eq!(
        oracle_client
            .try_set_price_decimals(&unauthorized_user, &10)
            .is_err(),
        true
    );
    assert_eq!(
        oracle_client
            .try_set_price_threshold(&unauthorized_user, &10)
            .is_err(),
        true
    );
    assert_eq!(
        oracle_client
            .try_disable_oracle(&unauthorized_user)
            .is_err(),
        true
    );
    assert_eq!(
        oracle_client.try_enable_oracle(&unauthorized_user).is_err(),
        true
    );
    {
        let oracle_client = asset_oracle::AssetOracleClient::new(&env, &oracle);
        let dummy_wasm = BytesN::from_array(&env, &[0; 32]);
        assert_eq!(
            oracle_client
                .try_upgrade(&unauthorized_user, &dummy_wasm)
                .is_err(),
            true
        );
    }
}

#[test]
#[should_panic(expected = "OracleError::OracleDisabled")]
fn test_price_calculation() {
    let env = Env::default();
    env.mock_all_auths(); // allow require_auth() checks in constructor/init

    // Prepare admin and token addresses
    let admin = Address::from_str(&env, ADMIN);
    let init_price_decimal: u32 = 1;
    let init_price_threshold: u64 = 1;

    let rwa_oracle = env.register(rwa_oracle::RwaOracle, (admin.clone(),));
    let rwa_oracle_client = ExternalOracleClient::new(&env, &rwa_oracle);
    let current_price: u128 = 1000_000_000;
    rwa_oracle_client.set_price_data(&current_price);
    let oracle = env.register(
        asset_oracle::AssetOracle,
        (
            admin.clone(),
            rwa_oracle.clone(),
            &init_price_decimal,
            &init_price_threshold,
        ),
    );

    let oracle_client = AssetOracleClient::new(&env, &oracle);
    oracle_client.set_price_decimals(&admin, &9);
    oracle_client.set_price_threshold(&admin, &60);

    let asset_amount: u128 = u128::pow(10, 22);
    let forward_price: u128 = oracle_client.fetch_forward_price(&asset_amount);
    let price: u128 = oracle_client.fetch_price();

    assert_eq!(current_price, price);
    assert_eq!(forward_price, asset_amount);

    // setting price 100,000 with 18 decimals
    let current_price: u128 = u128::pow(10, 23);
    rwa_oracle_client.set_price_data(&current_price);
    oracle_client.set_price_decimals(&admin, &18);

    let forward_price: u128 = oracle_client.fetch_forward_price(&asset_amount);
    assert_eq!(forward_price, asset_amount * u128::pow(10, 23 - 18));

    // setting price 123456789123456789123456 with 18 decimals
    let current_price: u128 = 123456789123456789123456u128;
    rwa_oracle_client.set_price_data(&current_price);
    oracle_client.set_price_decimals(&admin, &18);

    let asset_amount: u128 = 123456789123456789123456789u128;
    let forward_price: u128 = oracle_client.fetch_forward_price(&asset_amount);
    assert_eq!(forward_price, 15241578780673678546105680873648u128);

    let asset_amount_from_value: u128 = oracle_client.fetch_inverse_price(&forward_price);
    assert!((asset_amount - asset_amount_from_value) < 2);

    let big_num: u128 = 123456789123456789123456789123456789u128;
    assert_eq!(
        oracle_client.try_fetch_forward_price(&big_num).is_err(),
        true
    );
    rwa_oracle_client.set_price_data(&1u128);

    env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + 1,
        timestamp: env.ledger().timestamp() + 5,
        ..env.ledger().get()
    });

    assert_eq!(
        oracle_client.try_fetch_inverse_price(&big_num).is_err(),
        true
    );

    oracle_client.disable_oracle(&admin);

    assert_eq!(
        oracle_client
            .try_fetch_forward_price(&asset_amount)
            .is_err(),
        true
    );
    assert_eq!(
        oracle_client
            .try_fetch_inverse_price(&forward_price)
            .is_err(),
        true
    );
    oracle_client.fetch_price();
}

#[test]
#[should_panic(expected = "OracleError::OracleStalePrice")]
fn try_price_threshold() {
    let env = Env::default();
    env.mock_all_auths(); // allow require_auth() checks in constructor/init

    // Prepare admin and token addresses
    let admin = Address::from_str(&env, ADMIN);
    let init_price_decimal: u32 = 1;
    let init_price_threshold: u64 = 1;

    let rwa_oracle = env.register(rwa_oracle::RwaOracle, (admin.clone(),));
    let rwa_oracle_client = ExternalOracleClient::new(&env, &rwa_oracle);
    rwa_oracle_client.set_price_data(&1000_000_000);
    let oracle = env.register(
        asset_oracle::AssetOracle,
        (
            admin.clone(),
            rwa_oracle.clone(),
            &init_price_decimal,
            &init_price_threshold,
        ),
    );
    let oracle_client = AssetOracleClient::new(&env, &oracle);
    oracle_client.set_price_decimals(&admin, &9);
    oracle_client.set_price_threshold(&admin, &60);

    assert_eq!(oracle_client.fetch_price(), 1000_000_000);

    env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + 60,
        timestamp: env.ledger().timestamp() + 60,
        ..env.ledger().get()
    });

    assert_eq!(oracle_client.fetch_price(), 1000_000_000);

    env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + 60,
        timestamp: env.ledger().timestamp() + 60,
        ..env.ledger().get()
    });

    let _ = oracle_client.fetch_price();
}

#[test]
fn temp_storage_resets_on_new_ledger() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::from_str(&env, ADMIN);
    let init_price_decimal: u32 = 9;
    let init_price_threshold: u64 = 60;

    let rwa_oracle = env.register(rwa_oracle::RwaOracle, (admin.clone(),));
    let rwa_oracle_client = ExternalOracleClient::new(&env, &rwa_oracle);
    rwa_oracle_client.set_price_data(&1000_000_000);
    let oracle = env.register(
        asset_oracle::AssetOracle,
        (
            admin.clone(),
            rwa_oracle.clone(),
            &init_price_decimal,
            &init_price_threshold,
        ),
    );
    let oracle_client = AssetOracleClient::new(&env, &oracle);

    assert_eq!(
        oracle_client.fetch_forward_price(&1000_000_000u128),
        u128::pow(10, 9)
    );

    assert_eq!(oracle_client.get_cached_price(), u128::pow(10, 9));

    env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + 10,
        timestamp: env.ledger().timestamp() + 10,
        ..env.ledger().get()
    });
    // Temp storage is wiped
    assert_eq!(oracle_client.get_cached_price(), 0);
}
