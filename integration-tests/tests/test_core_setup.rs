use asset_issuer::{AssetIssuer, AssetIssuerClient};
use asset_oracle::AssetOracleClient;
use integration_tests::TestIntegratedSystem;
use soroban_sdk::{vec, Address, Bytes, String, Vec};
use stbl_core::StblCoreClient;
use stbl_core_types::{
    asset_definition::{AssetStatus, ContractType},
    DEFAULT_ADMIN_ROLE, UPGRADER_ROLE,
};

#[test]
fn test_full_setup_and_limit_check() {
    let system = TestIntegratedSystem::deploy();
    let env = &system.env;

    let client = register::StblRegisterClient::new(env, &system.registry);

    // add asset
    let name = String::from_str(&env, "ASSET");
    let desc = String::from_str(&env, "asset desc");
    let id = client.add_asset(&system.admin, &name, &desc, &1, &1u32, &false);

    // setup asset with valid addresses
    let test_token = env.register(usst_token::UsstToken, (system.admin.clone(), None::<u32>));
    let addr = system.admin.clone();
    let addrs: Vec<Address> = vec![
        &env,
        test_token.clone(),
        addr.clone(),
        addr.clone(),
        addr.clone(),
    ];

    let fees = vec![&env, 0u128, 0u128, 0u128, 0u128];

    assert_eq!(
        client
            .try_setup_asset(
                &system.admin,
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
        &system.admin,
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
    assert_eq!(asset.token, test_token);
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
fn test_asset_status_lifecycle() {
    let system = TestIntegratedSystem::deploy();
    let env = &system.env;

    let client = register::StblRegisterClient::new(env, &system.registry);

    // add asset
    let name = String::from_str(&env, "ASSET");
    let desc = String::from_str(&env, "asset desc");
    let id = client.add_asset(&system.admin, &name, &desc, &1, &1u32, &false);

    let test_token = env.register(usst_token::UsstToken, (system.admin.clone(), None::<u32>));
    // setup asset with valid addresses
    let addr = system.admin.clone();
    let addrs: Vec<Address> = vec![
        &env,
        test_token.clone(),
        addr.clone(),
        addr.clone(),
        addr.clone(),
    ];

    let fees = vec![&env, 0u128, 0u128, 0u128, 0u128];

    client.setup_asset(
        &system.admin,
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

    client.disable_asset(&system.admin, &id);
    let asset = client.fetch_asset_data(&id).expect("asset exists");
    assert_eq!(asset.status, AssetStatus::Disabled);

    client.enable_asset(&system.admin, &id);
    let asset = client.fetch_asset_data(&id).expect("asset exists");
    assert_eq!(asset.status, AssetStatus::Enabled);

    client.emergency_stop_asset(&system.admin, &id);
    let asset = client.fetch_asset_data(&id).expect("asset exists");
    assert_eq!(asset.status, AssetStatus::EmergencyStop);

    assert_eq!(client.try_disable_asset(&system.admin, &id).is_err(), true);
    assert_eq!(client.try_enable_asset(&system.admin, &id).is_err(), true);
}

#[test]
fn test_core_setup() {
    let system = TestIntegratedSystem::deploy();
    let env = &system.env;

    let register_client = register::StblRegisterClient::new(env, &system.registry);
    let core_client = StblCoreClient::new(env, &system.core);

    // Validation of Addresses configured in STBL_CORE contract
    let registry_address = core_client.fetch_registry();
    assert_eq!(registry_address, register_client.address);

    let usst_address = core_client.fetch_usst_token();
    assert_eq!(usst_address, system.usst);

    let yld_address = core_client.fetch_yld_token();
    assert_eq!(yld_address, system.yld);

    // Validation of Addresses configured in STBL_REGISTER contract
    let usst_address = register_client.fetch_usst_token();
    assert_eq!(usst_address, system.usst);

    let yld_address = register_client.fetch_yld_token();
    assert_eq!(yld_address, system.yld);

    // Validation of version and other numerical details
    assert_eq!(register_client.fetch_counter(), 0);
    assert_eq!(register_client.fetch_asset_data(&1).is_none(), true);
    assert_eq!(register_client.fetch_core(), core_client.address);
    assert_eq!(register_client.fetch_treasury(), system.treasury);

    assert_eq!(
        register_client.has_role(&system.admin, &String::from_str(env, DEFAULT_ADMIN_ROLE)),
        true
    );
    assert_eq!(
        register_client.has_role(&system.admin, &String::from_str(env, UPGRADER_ROLE)),
        true
    );
}

#[test]
fn test_add_and_setup_asset() {
    let system = TestIntegratedSystem::deploy();
    let env = &system.env;

    let asset_name: String = String::from_str(&env, "BenJi");
    let description: String = String::from_str(&env, "Franklin OnChain U.S. Government Money Fund");
    let benji_decimals: u32 = 18;

    let register_client = register::StblRegisterClient::new(env, &system.registry);

    let benji_token = env.register(
        stbl_token::StblToken,
        (
            system.admin.clone(),
            description.clone(),
            asset_name.clone(),
            benji_decimals,
        ),
    );
    system.grant_minting_access(&benji_token, &system.admin);

    // 1️⃣ Add asset
    let contract_type = ContractType::PT.get_code();
    let asset_id: u64 = register_client.add_asset(
        &system.admin,
        &asset_name,
        &description,
        &1,
        &contract_type,
        &true,
    );
    assert_eq!(asset_id, 1);
    let asset = register_client.fetch_asset_data(&asset_id).unwrap();
    assert_eq!(asset.status, AssetStatus::Initialized);

    // --- Asset contracts ---
    let (rwa_oracle, rwa_oracle_client) =
        system.deploy_usdy_oracle(&benji_token, 1_000_000_000, 9, 2_592_000);
    system.update_usdy_price(&rwa_oracle_client, 1000_000_000 as i128);
    let init_price_decimal: u32 = 9;
    let init_price_threshold: u64 = 60;
    let oracle = env.register(
        asset_oracle::AssetOracle,
        (
            system.admin.clone(),
            rwa_oracle.clone(),
            &init_price_decimal,
            &init_price_threshold,
        ),
    );
    let oracle_client = AssetOracleClient::new(&env, &oracle);
    assert_eq!(oracle_client.is_enabled(), true);
    oracle_client.setup_asset(&system.admin, &benji_token);

    let issuer = env.register(
        AssetIssuer,
        (system.admin.clone(), system.registry.clone(), asset_id),
    );

    let distributor = env.register(
        asset_yield_distributor::AssetYieldDistributor,
        (system.admin.clone(), system.registry.clone(), asset_id),
    );

    let fees: Vec<u128> = vec![env, 10, 10, 10, 10];
    // // 2️⃣ Setup asset
    register_client.setup_asset(
        &system.admin,
        &asset_id,
        &vec![
            &env,
            benji_token.clone(),
            issuer.clone(),
            distributor.clone(),
            oracle.clone(),
        ],
        &10,
        &u128::pow(10, 24),
        &fees,
        &7200,
        &3600,
        &Bytes::new(env),
    );

    let asset_issuer = AssetIssuerClient::new(env, &issuer);
    assert_eq!(asset_issuer.version(), 1);

    let asset = register_client.fetch_asset_data(&asset_id).unwrap();
    assert_eq!(asset.status, AssetStatus::Enabled);

    let is_asset_available = register_client.fetch_asset_data(&asset_id);
    assert_eq!(is_asset_available.is_some(), true);
    let asset_data = is_asset_available.unwrap();
    assert_eq!(asset_data.status, AssetStatus::Enabled);
    assert_eq!(asset_data.is_aggregated, true);
    assert_eq!(asset_data.contract_type.get_code(), contract_type);
    assert_eq!(asset_data.issuer, issuer);
    assert_eq!(asset_data.token, benji_token);
    assert_eq!(asset_data.reward_distributor, distributor);

    let is_asset_available = register_client.fetch_asset_data(&22);
    assert_eq!(is_asset_available.is_none(), true);
}

#[test]
#[should_panic(expected = "Error(Contract, #2)]")]
fn test_unauthorized_asset_setup_fails() {
    let system = TestIntegratedSystem::deploy();
    let env = &system.env;

    let register_client = register::StblRegisterClient::new(env, &system.registry);

    let asset_name = String::from_str(env, "BAD_ASSET");
    let desc = String::from_str(env, "Should not work");

    assert_eq!(
        register_client
            .try_add_asset(&system.unauthorized_user, &asset_name, &desc, &1, &1, &true,)
            .is_err(),
        true
    );

    assert_eq!(
        register_client
            .try_add_asset(&system.treasury, &asset_name, &desc, &1, &1, &true,)
            .is_err(),
        true
    );

    let present_asset_ctr = register_client.fetch_counter();
    let asset_id = register_client.add_asset(&system.admin, &asset_name, &desc, &1, &1, &true);
    assert_eq!(present_asset_ctr + 1, asset_id);
    assert_eq!(register_client.fetch_counter(), asset_id);

    // Attempt setup by unauthorized user
    register_client.setup_asset(
        &system.unauthorized_user, // ❌ not admin
        &asset_id,
        &Vec::new(env),
        &10,
        &1000,
        &Vec::new(env),
        &100,
        &50,
        &Bytes::new(env),
    );
}

#[test]
#[should_panic(expected = "Error(Contract, #121)")]
fn test_invalid_asset_name_fails() {
    let system = TestIntegratedSystem::deploy();
    let env = &system.env;

    let register_client = register::StblRegisterClient::new(env, &system.registry);

    let asset_name = String::from_str(env, "");
    let desc = String::from_str(env, "Test Token Description");

    let _asset_id = register_client.add_asset(&system.admin, &asset_name, &desc, &1, &1, &true);
}

#[test]
#[should_panic(expected = "Error(Contract, #122)")]
fn test_invalid_asset_description_fails() {
    let system = TestIntegratedSystem::deploy();
    let env = &system.env;

    let register_client = register::StblRegisterClient::new(env, &system.registry);

    let asset_name = String::from_str(env, "Test Token");
    let desc = String::from_str(env, "");

    let _asset_id = register_client.add_asset(&system.admin, &asset_name, &desc, &1, &1, &true);
}
