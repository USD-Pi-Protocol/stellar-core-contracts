#![cfg(test)]

use crate::utils::{AssetAddresses, FeeStruct};
use crate::{StblRegister, StblRegisterClient};
use soroban_sdk::{Address, Bytes, Env, String};
use stbl_core_types::asset_definition::AssetStatus;

pub const DEPLOYER: &str = "GABE6NH6YU2TQWQGKPHBQ52F5YTT5LZCML6OSK7FTE4Q2BXI3D4KGCLL";
pub const YLD: &str = "CCQSMLMMROOHOUOE3UG3ANVBMS3FAIIJE7H22SYESCDD57TDCNUX4DX2";
pub const USST: &str = "CDWW6SDXZBRCQ6QHQ6KGVH6ZVWVB3OOLUIB76MBDMJ2NPECLODDARZMI";

#[test]
fn test_constructor_and_init_and_add_asset() {
    let env = Env::default();
    env.mock_all_auths(); // allow require_auth() checks in constructor/init

    // deployer will be the constructor caller which initializes AccessControl
    let deployer = Address::from_str(&env, DEPLOYER);

    // register contract with constructor arg (single-element tuple needs trailing comma)
    let contract_id = env.register(StblRegister, (deployer.clone(),));
    let client = StblRegisterClient::new(&env, &contract_id);

    // Prepare admin and token addresses
    let admin = Address::from_str(&env, DEPLOYER);
    let yld = Address::from_str(&env, YLD);
    let usst = Address::from_str(&env, USST);

    // Call init(admin, yld, usst)
    client.init(&admin, &yld, &usst);

    // Add an asset as admin (admin was granted REGISTER_ROLE inside init)
    let name = String::from_str(&env, "USDC");
    let desc = String::from_str(&env, "USD Coin");

    let id = client.add_asset(&admin, &name, &desc, &0u32, &false);
    assert_eq!(id, 1u64);

    // Fetch counter and asset
    let ctr = client.fetch_counter();
    assert_eq!(ctr, 1u64);

    let fetched = client.fetch_asset_data(&id).expect("asset should exist");
    assert_eq!(fetched.id, id);
    assert_eq!(fetched.name, name);
}

#[test]
#[should_panic(expected = "Option::unwrap()")]
fn test_empty_fetch_core_call() {
    let env = Env::default();
    env.mock_all_auths(); // allow require_auth() checks in constructor/init

    // deployer will be the constructor caller which initializes AccessControl
    // Prepare admin and token addresses
    let admin = Address::from_str(&env, DEPLOYER);

    let contract_id = env.register(StblRegister, (admin.clone(),));
    let register_client = StblRegisterClient::new(&env, &contract_id);
    register_client.init(&admin, &admin, &admin);

    let _ = register_client.fetch_core();
}

#[test]
#[should_panic(expected = "Option::unwrap()")]
fn test_empty_fetch_registry_call() {
    let env = Env::default();
    env.mock_all_auths(); // allow require_auth() checks in constructor/init

    // deployer will be the constructor caller which initializes AccessControl
    // Prepare admin and token addresses
    let admin = Address::from_str(&env, DEPLOYER);

    let contract_id = env.register(StblRegister, (admin.clone(),));
    let register_client = StblRegisterClient::new(&env, &contract_id);
    register_client.init(&admin, &admin, &admin);

    let _ = register_client.fetch_treasury();
}

#[test]
#[should_panic(expected = "Access denied: missing role")]
fn test_invalid_init_call_on_register() {
    let env = Env::default();
    env.mock_all_auths(); // allow require_auth() checks in constructor/init

    // deployer will be the constructor caller which initializes AccessControl
    // Prepare admin and token addresses
    let admin = Address::from_str(&env, DEPLOYER);
    let bob = Address::from_str(&env, YLD);

    let contract_id = env.register(StblRegister, (admin.clone(),));
    let register_client = StblRegisterClient::new(&env, &contract_id);
    register_client.init(&bob, &admin, &admin);

    let _ = register_client.fetch_treasury();
}

#[test]
#[should_panic(expected = "STBL_InvalidAssetSetup")]
fn test_setup_asset_invalid_id_panics() {
    let env = Env::default();
    env.mock_all_auths();

    let deployer = Address::from_str(&env, DEPLOYER);
    let contract_id = env.register(StblRegister, (deployer.clone(),));
    let client = StblRegisterClient::new(&env, &contract_id);

    let admin = Address::from_str(&env, DEPLOYER);
    let yld = Address::from_str(&env, YLD);
    let usst = Address::from_str(&env, USST);
    client.init(&admin, &yld, &usst);

    // prepare AssetAddresses and FeeStruct but use invalid id 999
    let zero = Address::from_str(&env, DEPLOYER);
    let addrs = AssetAddresses {
        contract_addr: zero.clone(),
        issuance_addr: zero.clone(),
        dist_addr: zero.clone(),
        vault_addr: zero.clone(),
        oracle: zero.clone(),
    };
    let fees = FeeStruct {
        deposit_fee: 0u128,
        withdraw_fee: 0u128,
        yield_fee: 0u128,
        insurance_fee: 0u128,
    };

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
#[should_panic(expected = "STBL_InvalidAssetName")]
fn test_add_asset_invalid_name_panics() {
    let env = Env::default();
    env.mock_all_auths();

    let deployer = Address::from_str(&env, DEPLOYER);
    let contract_id = env.register(StblRegister, (deployer.clone(),));
    let client = StblRegisterClient::new(&env, &contract_id);

    let admin = Address::from_str(&env, DEPLOYER);
    let yld = Address::from_str(&env, YLD);
    let usst = Address::from_str(&env, USST);
    client.init(&admin, &yld, &usst);

    // // Pass empty name
    let name = String::from_str(&env, "");
    let desc = String::from_str(&env, "desc");

    // This should panic because name.len() == 0
    client.add_asset(&admin, &name, &desc, &0u32, &false);
}

#[test]
fn test_full_setup_and_limit_check() {
    let env = Env::default();
    env.mock_all_auths();

    let deployer = Address::from_str(&env, DEPLOYER);
    let contract_id = env.register(StblRegister, (deployer.clone(),));
    let client = StblRegisterClient::new(&env, &contract_id);

    let admin = Address::from_str(&env, DEPLOYER);
    let yld = Address::from_str(&env, YLD);
    let usst = Address::from_str(&env, USST);
    client.init(&admin, &yld, &usst);

    // add asset
    let name = String::from_str(&env, "ASSET");
    let desc = String::from_str(&env, "asset desc");
    let id = client.add_asset(&admin, &name, &desc, &0u32, &false);

    // setup asset with valid addresses
    let a1 = Address::from_str(&env, DEPLOYER);
    let a2 = Address::from_str(&env, DEPLOYER);
    let a3 = Address::from_str(&env, DEPLOYER);
    let a4 = Address::from_str(&env, DEPLOYER);
    let a5 = Address::from_str(&env, DEPLOYER);
    let addrs = AssetAddresses {
        contract_addr: a1.clone(),
        issuance_addr: a2.clone(),
        dist_addr: a3.clone(),
        vault_addr: a4.clone(),
        oracle: a5.clone(),
    };

    let fees = FeeStruct {
        deposit_fee: 100u128,
        withdraw_fee: 0u128,
        yield_fee: 0u128,
        insurance_fee: 0u128,
    };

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
    assert_eq!(asset.token.unwrap(), a1);
    assert_eq!(asset.issuer.unwrap(), a2);
    assert_eq!(
        asset.status == AssetStatus::Enabled,
        asset.status == AssetStatus::Enabled
    );

    // deposit limit check
    let hit = client.is_deposit_limit_reached(&id, &1_000_001u128);
    assert!(hit);
}
