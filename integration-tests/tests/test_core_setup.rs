use asset_issuer::AssetIssuerClient;
use integration_tests::TestIntegratedSystem;
use soroban_sdk::{vec, Bytes, String, Vec};

use stbl_core::StblCoreClient;
use stbl_core_interfaces::oracle::{AssetOracleClient, ExternalOracleClient};
use stbl_core_types::{
    asset_definition::{AssetStatus, ContractType},
    DEFAULT_ADMIN_ROLE, UPGRADER_ROLE,
};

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
    assert_eq!(register_client.version(), 1);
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

    let register_client = register::StblRegisterClient::new(env, &system.registry);

    let benji_token = env.register(stbl_token::StblToken, (system.admin.clone(),));
    system.grant_minting_access(&benji_token, &system.admin);

    let asset_name: String = String::from_str(&env, "BenJi");
    let description: String = String::from_str(&env, "Franklin OnChain U.S. Government Money Fund");
    // 1️⃣ Add asset
    let asset_id: u64 =
        register_client.add_asset(&system.admin, &asset_name, &description, &1, &1, &true);
    assert_eq!(asset_id, 1);
    let asset = register_client.fetch_asset_data(&asset_id).unwrap();
    assert_eq!(asset.status, AssetStatus::Initialized);

    // --- Asset contracts ---
    let rwa_oracle = env.register(rwa_oracle::RwaOracle, (system.admin.clone(),));
    let rwa_oracle_client = ExternalOracleClient::new(env, &rwa_oracle);
    rwa_oracle_client.set_price_data(&1000_000_000);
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

    let issuer = env.register(
        asset_issuer::AssetIssuer,
        (system.admin.clone(), system.registry.clone(), asset_id),
    );

    let vault = env.register(
        asset_vault::AssetVault,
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
            vault.clone(),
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
    assert_eq!(
        asset_data.contract_type.get_code(),
        ContractType::LT.get_code()
    );
    assert_eq!(asset_data.issuer, Some(issuer));
    assert_eq!(asset_data.token, Some(benji_token));
    assert_eq!(asset_data.reward_distributor, Some(distributor));
    assert_eq!(asset_data.vault, Some(vault));

    let is_asset_available = register_client.fetch_asset_data(&22);
    assert_eq!(is_asset_available.is_none(), true);
}

#[test]
#[should_panic(expected = "Access denied: missing role")]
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
#[should_panic(expected = "Error(Contract, #201)")]
fn test_invalid_asset_name_fails() {
    let system = TestIntegratedSystem::deploy();
    let env = &system.env;

    let register_client = register::StblRegisterClient::new(env, &system.registry);

    let asset_name = String::from_str(env, "");
    let desc = String::from_str(env, "Test Token Description");

    let _asset_id = register_client.add_asset(&system.admin, &asset_name, &desc, &1, &1, &true);
}

#[test]
#[should_panic(expected = "STBL_InvalidAssetName")]
fn test_invalid_asset_description_fails() {
    let system = TestIntegratedSystem::deploy();
    let env = &system.env;

    let register_client = register::StblRegisterClient::new(env, &system.registry);

    let asset_name = String::from_str(env, "Test Token");
    let desc = String::from_str(env, "");

    let _asset_id = register_client.add_asset(&system.admin, &asset_name, &desc, &1, &1, &true);
}
