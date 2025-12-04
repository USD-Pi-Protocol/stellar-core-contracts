use register::{StblRegister, StblRegisterClient};
use stbl_core::{StblCore, StblCoreClient};
use soroban_sdk::{Address, Env};

pub const ALICE: &str = "GABE6NH6YU2TQWQGKPHBQ52F5YTT5LZCML6OSK7FTE4Q2BXI3D4KGCLL";
pub const BOB: &str = "GAIH3ULLFQ4DGSECF2AR555KZ4KNDGEKN4AFI4SU2M7B43MGK3QJZNSR";
pub const YLD: &str = "CCQSMLMMROOHOUOE3UG3ANVBMS3FAIIJE7H22SYESCDD57TDCNUX4DX2";
pub const USST: &str = "CDWW6SDXZBRCQ6QHQ6KGVH6ZVWVB3OOLUIB76MBDMJ2NPECLODDARZMI";

#[test]
fn test_init_register_and_core_contract() {
    let env = Env::default();
    env.mock_all_auths(); // allow require_auth() checks in constructor/init

    // deployer will be the constructor caller which initializes AccessControl
    // Prepare admin and token addresses
    let admin = Address::from_str(&env, ALICE);
    let user = Address::from_str(&env, BOB);
    let yld = Address::from_str(&env, YLD);
    let usst = Address::from_str(&env, USST);

    let contract_id = env.register(StblRegister, (admin.clone(),));
    let register_client = StblRegisterClient::new(&env, &contract_id);
    register_client.init(&admin, &yld, &usst);

    let contract_id = env.register(StblCore, (admin.clone(), contract_id.clone()));
    let core_client = StblCoreClient::new(&env, &contract_id);

    // Validation of Addresses configured in STBL_CORE contract
    let registry_address = core_client.fetch_registry();
    assert_eq!(registry_address, register_client.address);

    let usst_address = core_client.fetch_usst_token();
    assert_eq!(usst_address, usst);

    let yld_address = core_client.fetch_yld_token();
    assert_eq!(yld_address, yld);

    // Validation of Addresses configured in STBL_REGISTER contract
    let usst_address = register_client.fetch_usst_token();
    assert_eq!(usst_address, usst);

    let yld_address = register_client.fetch_yld_token();
    assert_eq!(yld_address, yld);

    // Validation of version and other numerical details
    assert_eq!(register_client.version(), 1);
    assert_eq!(register_client.fetch_counter(), 0);
    assert_eq!(register_client.fetch_asset_data(&1).is_none(), true);

    register_client.set_core(&admin, &core_client.address);
    register_client.set_treasury(&admin, &user);

    assert_eq!(register_client.fetch_core(), core_client.address);
    assert_eq!(register_client.fetch_treasury(), user);

}

#[test]
fn test_init_register_and_core_contract2() {
    let env = Env::default();
    env.mock_all_auths(); // allow require_auth() checks in constructor/init

    // deployer will be the constructor caller which initializes AccessControl
    // Prepare admin and token addresses
    let admin = Address::from_str(&env, ALICE);
    let user = Address::from_str(&env, BOB);
    let yld = Address::from_str(&env, YLD);
    let usst = Address::from_str(&env, USST);

    let contract_id = env.register(StblRegister, (admin.clone(),));
    let register_client = StblRegisterClient::new(&env, &contract_id);
    register_client.init(&admin, &yld, &usst);

    let contract_id = env.register(StblCore, (admin.clone(), contract_id.clone()));
    let core_client = StblCoreClient::new(&env, &contract_id);

    // Validation of Addresses configured in STBL_CORE contract
    let registry_address = core_client.fetch_registry();
    assert_eq!(registry_address, register_client.address);

    let usst_address = core_client.fetch_usst_token();
    assert_eq!(usst_address, usst);

    let yld_address = core_client.fetch_yld_token();
    assert_eq!(yld_address, yld);

    // Validation of Addresses configured in STBL_REGISTER contract
    let usst_address = register_client.fetch_usst_token();
    assert_eq!(usst_address, usst);

    let yld_address = register_client.fetch_yld_token();
    assert_eq!(yld_address, yld);

    // Validation of version and other numerical details
    assert_eq!(register_client.version(), 1);
    assert_eq!(register_client.fetch_counter(), 0);
    assert_eq!(register_client.fetch_asset_data(&1).is_none(), true);

    register_client.set_core(&admin, &core_client.address);
    register_client.set_treasury(&admin, &user);

    assert_eq!(register_client.fetch_core(), core_client.address);
    assert_eq!(register_client.fetch_treasury(), user);

}

#[test]
fn test_init_register_and_core_contract3() {
    let env = Env::default();
    env.mock_all_auths(); // allow require_auth() checks in constructor/init

    // deployer will be the constructor caller which initializes AccessControl
    // Prepare admin and token addresses
    let admin = Address::from_str(&env, ALICE);
    let user = Address::from_str(&env, BOB);
    let yld = Address::from_str(&env, YLD);
    let usst = Address::from_str(&env, USST);

    let contract_id = env.register(StblRegister, (admin.clone(),));
    let register_client = StblRegisterClient::new(&env, &contract_id);
    register_client.init(&admin, &yld, &usst);

    let contract_id = env.register(StblCore, (admin.clone(), contract_id.clone()));
    let core_client = StblCoreClient::new(&env, &contract_id);

    // Validation of Addresses configured in STBL_CORE contract
    let registry_address = core_client.fetch_registry();
    assert_eq!(registry_address, register_client.address);

    let usst_address = core_client.fetch_usst_token();
    assert_eq!(usst_address, usst);

    let yld_address = core_client.fetch_yld_token();
    assert_eq!(yld_address, yld);

    // Validation of Addresses configured in STBL_REGISTER contract
    let usst_address = register_client.fetch_usst_token();
    assert_eq!(usst_address, usst);

    let yld_address = register_client.fetch_yld_token();
    assert_eq!(yld_address, yld);

    // Validation of version and other numerical details
    assert_eq!(register_client.version(), 1);
    assert_eq!(register_client.fetch_counter(), 0);
    assert_eq!(register_client.fetch_asset_data(&1).is_none(), true);

    register_client.set_core(&admin, &core_client.address);
    register_client.set_treasury(&admin, &user);

    assert_eq!(register_client.fetch_core(), core_client.address);
    assert_eq!(register_client.fetch_treasury(), user);

}
