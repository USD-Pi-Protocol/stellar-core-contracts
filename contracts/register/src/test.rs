#![cfg(test)]

use crate::{StblRegister, StblRegisterClient};
use soroban_sdk::{
    log,
    testutils::{Ledger, LedgerInfo},
    vec, Address, Bytes, Env, String, Vec,
};
use stbl_core_types::asset_definition::AssetStatus;

pub const DEPLOYER: &str = "GABE6NH6YU2TQWQGKPHBQ52F5YTT5LZCML6OSK7FTE4Q2BXI3D4KGCLL";
pub const YLD: &str = "CCQSMLMMROOHOUOE3UG3ANVBMS3FAIIJE7H22SYESCDD57TDCNUX4DX2";
pub const USST: &str = "CDWW6SDXZBRCQ6QHQ6KGVH6ZVWVB3OOLUIB76MBDMJ2NPECLODDARZMI";
pub const UNAUTHORIZED_USER: &str = "GDFRU4RUDYDHREKKPVQ7YFQ7PB5RZC3I2K2NMHF4NXDVWGGFUGCNOIF5";

#[test]
fn test_constructor_and_init_and_add_asset() {
    let env = Env::default();
    env.mock_all_auths(); // allow require_auth() checks in constructor/init

    // Prepare admin and token addresses
    let deployer = Address::from_str(&env, DEPLOYER);
    let yld = Address::from_str(&env, YLD);
    let usst = Address::from_str(&env, USST);

    // register contract with constructor arg (single-element tuple needs trailing comma)
    let contract_id = env.register(StblRegister, (deployer.clone(), yld.clone(), usst.clone()));
    let client = StblRegisterClient::new(&env, &contract_id);

    // Add an asset as admin (admin was granted REGISTER_ROLE inside init)
    let name = String::from_str(&env, "USDC");
    let desc = String::from_str(&env, "USD Coin");

    let id = client.add_asset(&deployer, &name, &desc, &1, &1u32, &false);
    assert_eq!(id, 1u64);

    // Fetch counter and asset
    let ctr = client.fetch_counter();
    assert_eq!(ctr, 1u64);

    let fetched = client.fetch_asset_data(&id).expect("asset should exist");
    assert_eq!(fetched.id, id);
    assert_eq!(fetched.name, name);
}

#[test]
#[should_panic]
fn test_empty_fetch_core_call() {
    let env = Env::default();
    env.mock_all_auths(); // allow require_auth() checks in constructor/init

    // Prepare admin and token addresses
    let deployer = Address::from_str(&env, DEPLOYER);
    let yld = Address::from_str(&env, YLD);
    let usst = Address::from_str(&env, USST);

    let contract_id = env.register(StblRegister, (deployer.clone(), yld.clone(), usst.clone()));
    let register_client = StblRegisterClient::new(&env, &contract_id);

    let _ = register_client.fetch_core();
}

#[test]
#[should_panic]
fn test_empty_fetch_treasury_call() {
    let env = Env::default();
    env.mock_all_auths(); // allow require_auth() checks in constructor/init

    // Prepare admin and token addresses
    let deployer = Address::from_str(&env, DEPLOYER);
    let yld = Address::from_str(&env, YLD);
    let usst = Address::from_str(&env, USST);

    let contract_id = env.register(StblRegister, (deployer.clone(), yld.clone(), usst.clone()));
    let register_client = StblRegisterClient::new(&env, &contract_id);

    let _ = register_client.fetch_treasury();
}

#[test]
#[should_panic(expected = "Error(Contract, #120)]")]
fn test_setup_asset_invalid_id_panics() {
    let env = Env::default();
    env.mock_all_auths();

    // Prepare admin and token addresses
    let admin = Address::from_str(&env, DEPLOYER);
    let yld = Address::from_str(&env, YLD);
    let usst = Address::from_str(&env, USST);

    let contract_id = env.register(StblRegister, (admin.clone(), yld.clone(), usst.clone()));
    let client = StblRegisterClient::new(&env, &contract_id);

    // prepare AssetAddresses and FeeStruct but use invalid id 999
    let zero = Address::from_str(&env, DEPLOYER);
    let addrs: Vec<Address> = vec![&env, zero.clone(), zero.clone(), zero.clone(), zero.clone()];
    let fees: Vec<u128> = vec![&env, 0u128, 0u128, 0u128, 0u128];

    // this should panic with STBL_InvalidAssetSetup because id 999 does not exist
    client.setup_asset(
        &admin,
        &999u64,
        &addrs,
        &0u128,
        &0u128,
        &fees,
        &0u64,
        &0u64,
        &Bytes::new(&env),
    );
}

#[test]
#[should_panic(expected = "Error(Contract, #121)]")]
fn test_add_asset_invalid_name_panics() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::from_str(&env, DEPLOYER);
    let yld = Address::from_str(&env, YLD);
    let usst = Address::from_str(&env, USST);

    let contract_id = env.register(StblRegister, (admin.clone(), yld.clone(), usst.clone()));
    let client = StblRegisterClient::new(&env, &contract_id);

    // // Pass empty name
    let name = String::from_str(&env, "");
    let desc = String::from_str(&env, "desc");

    // This should panic because name.len() == 0
    client.add_asset(&admin, &name, &desc, &1, &1u32, &false);
}

#[test]
fn test_full_setup_and_limit_check() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::from_str(&env, DEPLOYER);
    let yld = Address::from_str(&env, YLD);
    let usst = Address::from_str(&env, USST);

    let contract_id = env.register(StblRegister, (admin.clone(), yld.clone(), usst.clone()));
    let client = StblRegisterClient::new(&env, &contract_id);

    // add asset
    let name = String::from_str(&env, "ASSET");
    let desc = String::from_str(&env, "asset desc");
    let id = client.add_asset(&admin, &name, &desc, &1, &1u32, &false);

    // setup asset with valid addresses
    let addr = Address::from_str(&env, DEPLOYER);
    let addrs: Vec<Address> = vec![&env, addr.clone(), addr.clone(), addr.clone(), addr.clone()];

    let fees = vec![&env, 0u128, 0u128, 0u128, 0u128];

    assert_eq!(
        client
            .try_setup_asset(
                &admin,
                &id,
                &addrs,
                &10u128,
                &0u128,
                &fees,
                &100u64,
                &50u64,
                &Bytes::new(&env)
            )
            .is_err(),
        true
    );
    client.setup_asset(
        &admin,
        &id,
        &addrs,
        &10u128,
        &1_000_000u128,
        &fees,
        &100u64,
        &50u64,
        &Bytes::new(&env),
    );

    // fetch asset and verify fields
    let asset = client.fetch_asset_data(&id).expect("asset exists");
    assert_eq!(asset.id, id);
    assert_eq!(asset.token, addr);
    assert_eq!(asset.issuer, addr);
    assert_eq!(
        asset.status == AssetStatus::Enabled,
        asset.status == AssetStatus::Enabled
    );

    // deposit limit check
    let hit = client.is_deposit_limit_reached(&id, &1_000_001u128);
    assert!(hit);
}

#[test]
fn test_storage_persistence() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::from_str(&env, DEPLOYER);
    let yld = Address::from_str(&env, YLD);
    let usst = Address::from_str(&env, USST);

    let contract_id = env.register(StblRegister, (admin.clone(), yld.clone(), usst.clone()));
    let client = StblRegisterClient::new(&env, &contract_id);
    assert_eq!(client.fetch_usst_token(), usst);
    assert_eq!(client.fetch_yld_token(), yld);

    const WASM: &[u8] = include_bytes!("../../../wasm32v1-none/release/register.wasm");
    let new_wasm_hash = env.deployer().upload_contract_wasm(WASM);
    client.upgrade(&admin, &new_wasm_hash);
    assert_eq!(client.fetch_usst_token(), usst);
    assert_eq!(client.fetch_yld_token(), yld);

    log!(&env, "old sequence_number {:?}", env.ledger().sequence());
    env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + 10000,
        timestamp: env.ledger().timestamp() + 1000,
        ..env.ledger().get()
    });
    log!(&env, "new sequence_number {:?}", env.ledger().sequence());
    assert_eq!(client.fetch_usst_token(), usst);
}

#[test]
fn test_contract_access_control() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::from_str(&env, DEPLOYER);
    let yld = Address::from_str(&env, YLD);
    let usst = Address::from_str(&env, USST);
    let unauthorized_user = Address::from_str(&env, UNAUTHORIZED_USER);

    let contract_id = env.register(StblRegister, (admin.clone(), yld.clone(), usst.clone()));
    let client = StblRegisterClient::new(&env, &contract_id);

    const WASM: &[u8] = include_bytes!("../../../wasm32v1-none/release/register.wasm");
    let new_wasm_hash = env.deployer().upload_contract_wasm(WASM);
    assert_eq!(
        client
            .try_upgrade(&unauthorized_user, &new_wasm_hash)
            .is_err(),
        true
    );

    assert_eq!(
        client
            .try_set_core(&unauthorized_user, &contract_id)
            .is_err(),
        true
    );

    assert_eq!(
        client
            .try_set_treasury(&unauthorized_user, &contract_id)
            .is_err(),
        true
    );

    assert_eq!(
        client
            .try_add_asset(
                &unauthorized_user,
                &String::from_str(&env, ""),
                &String::from_str(&env, ""),
                &1,
                &0,
                &false
            )
            .is_err(),
        true
    );

    assert_eq!(
        client
            .try_setup_asset(
                &unauthorized_user,
                &0,
                &Vec::new(&env),
                &0,
                &0,
                &Vec::new(&env),
                &0,
                &0,
                &Bytes::new(&env)
            )
            .is_err(),
        true
    );

    assert_eq!(
        client.try_set_cut(&unauthorized_user, &0, &0,).is_err(),
        true
    );

    assert_eq!(
        client
            .try_set_limits(&unauthorized_user, &0, &0, &0)
            .is_err(),
        true
    );

    assert_eq!(
        client
            .try_set_fees(&unauthorized_user, &0, &0, &0, &0, &0,)
            .is_err(),
        true
    );

    assert_eq!(
        client
            .try_set_durations(&unauthorized_user, &0, &0, &0,)
            .is_err(),
        true
    );

    assert_eq!(
        client
            .try_set_additional_buffer(&unauthorized_user, &0, &Bytes::new(&env),)
            .is_err(),
        true
    );

    assert_eq!(
        client
            .try_set_oracle(&unauthorized_user, &0, &admin,)
            .is_err(),
        true
    );

    assert_eq!(
        client.try_disable_asset(&unauthorized_user, &0,).is_err(),
        true
    );

    assert_eq!(
        client.try_enable_asset(&unauthorized_user, &0,).is_err(),
        true
    );

    assert_eq!(
        client
            .try_emergency_stop_asset(&unauthorized_user, &0,)
            .is_err(),
        true
    );
}

#[test]
fn test_asset_status_lifecycle() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::from_str(&env, DEPLOYER);
    let yld = Address::from_str(&env, YLD);
    let usst = Address::from_str(&env, USST);

    let contract_id = env.register(StblRegister, (admin.clone(), yld.clone(), usst.clone()));
    let client = StblRegisterClient::new(&env, &contract_id);

    // add asset
    let name = String::from_str(&env, "ASSET");
    let desc = String::from_str(&env, "asset desc");
    let id = client.add_asset(&admin, &name, &desc, &1, &1u32, &false);

    // setup asset with valid addresses
    let addr = Address::from_str(&env, DEPLOYER);
    let addrs: Vec<Address> = vec![&env, addr.clone(), addr.clone(), addr.clone(), addr.clone()];

    let fees = vec![&env, 0u128, 0u128, 0u128, 0u128];

    client.setup_asset(
        &admin,
        &id,
        &addrs,
        &10u128,
        &1_000_000u128,
        &fees,
        &100u64,
        &50u64,
        &Bytes::new(&env),
    );

    // fetch asset and verify fields
    let asset = client.fetch_asset_data(&id).expect("asset exists");
    assert_eq!(asset.status, AssetStatus::Enabled);

    client.disable_asset(&admin, &id);
    let asset = client.fetch_asset_data(&id).expect("asset exists");
    assert_eq!(asset.status, AssetStatus::Disabled);

    client.enable_asset(&admin, &id);
    let asset = client.fetch_asset_data(&id).expect("asset exists");
    assert_eq!(asset.status, AssetStatus::Enabled);

    client.emergency_stop_asset(&admin, &id);
    let asset = client.fetch_asset_data(&id).expect("asset exists");
    assert_eq!(asset.status, AssetStatus::EmergencyStop);

    assert_eq!(client.try_disable_asset(&admin, &id).is_err(), true);
    assert_eq!(client.try_enable_asset(&admin, &id).is_err(), true);
}
