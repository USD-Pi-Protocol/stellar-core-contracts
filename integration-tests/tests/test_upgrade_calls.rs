use asset_issuer::AssetIssuerClient;
use asset_vault::AssetVaultClient;
use asset_yield_distributor::AssetYieldDistributorClient;
use integration_tests::TestIntegratedSystem;
use soroban_sdk::{Address, String};

use stbl_core::StblCoreClient;
use stbl_core_types::UPGRADER_ROLE;

#[test]
#[should_panic]
fn test_asset_issuer_upgrade_call() {
    let system = TestIntegratedSystem::deploy();
    let env = &system.env;

    let register_client = register::StblRegisterClient::new(env, &system.registry);

    let asset_name: String = String::from_str(&env, "BenJi");
    let description: String = String::from_str(&env, "Franklin OnChain U.S. Government Money Fund");
    let asset_id: u64 = system.deploy_and_setup_asset(asset_name, description);

    let asset = register_client.fetch_asset_data(&asset_id).unwrap();

    let issuer: Address = asset.issuer.clone().unwrap();

    // log!(env, "Deployed Token State {:?}", token);

    let issuer_client = AssetIssuerClient::new(env, &issuer);
    assert_eq!(issuer_client.version(), 1);

    const WASM: &[u8] = include_bytes!("../../wasm32v1-none/release/asset_issuer.wasm");
    let new_wasm_hash = env.deployer().upload_contract_wasm(WASM);

    assert_eq!(
        issuer_client
            .try_upgrade(&system.unauthorized_user, &new_wasm_hash)
            .is_err(),
        true
    );
    issuer_client.upgrade(&system.admin, &new_wasm_hash);
    assert_eq!(issuer_client.version(), 2);

    issuer_client.upgrade(&system.admin, &new_wasm_hash);
    assert_eq!(issuer_client.version(), 3);

    register_client.revoke_role(
        &system.admin,
        &system.admin,
        &String::from_str(env, UPGRADER_ROLE),
    );
    assert_eq!(
        issuer_client
            .try_upgrade(&system.admin, &new_wasm_hash)
            .is_err(),
        true
    );
    assert_eq!(issuer_client.version(), 3);
    assert_eq!(issuer_client.fetch_asset_id(), asset_id);
    issuer_client.upgrade(&system.treasury, &new_wasm_hash);
}

#[test]
#[should_panic]
fn test_asset_vault_upgrade_call() {
    let system = TestIntegratedSystem::deploy();
    let env = &system.env;

    let register_client = register::StblRegisterClient::new(env, &system.registry);

    let asset_name: String = String::from_str(&env, "BenJi");
    let description: String = String::from_str(&env, "Franklin OnChain U.S. Government Money Fund");
    let asset_id: u64 = system.deploy_and_setup_asset(asset_name, description);

    let asset = register_client.fetch_asset_data(&asset_id).unwrap();

    let asset_vault: Address = asset.vault.clone().unwrap();

    let asset_vault_client = AssetVaultClient::new(env, &asset_vault);
    assert_eq!(asset_vault_client.version(), 1);

    const WASM: &[u8] = include_bytes!("../../wasm32v1-none/release/asset_vault.wasm");
    let new_wasm_hash = env.deployer().upload_contract_wasm(WASM);

    assert_eq!(
        asset_vault_client
            .try_upgrade(&system.unauthorized_user, &new_wasm_hash)
            .is_err(),
        true
    );
    asset_vault_client.upgrade(&system.admin, &new_wasm_hash);
    assert_eq!(asset_vault_client.version(), 2);

    asset_vault_client.upgrade(&system.admin, &new_wasm_hash);
    assert_eq!(asset_vault_client.version(), 3);

    register_client.revoke_role(
        &system.admin,
        &system.admin,
        &String::from_str(env, UPGRADER_ROLE),
    );
    assert_eq!(
        asset_vault_client
            .try_upgrade(&system.admin, &new_wasm_hash)
            .is_err(),
        true
    );
    assert_eq!(asset_vault_client.version(), 3);
    assert_eq!(asset_vault_client.fetch_asset_id(), asset_id);
    asset_vault_client.upgrade(&system.treasury, &new_wasm_hash);
}

#[test]
#[should_panic]
fn test_asset_yield_distributor_upgrade_call() {
    let system = TestIntegratedSystem::deploy();
    let env = &system.env;

    let register_client = register::StblRegisterClient::new(env, &system.registry);

    let asset_name: String = String::from_str(&env, "BenJi");
    let description: String = String::from_str(&env, "Franklin OnChain U.S. Government Money Fund");
    let asset_id: u64 = system.deploy_and_setup_asset(asset_name, description);

    let asset = register_client.fetch_asset_data(&asset_id).unwrap();

    let asset_yield_distributor: Address = asset.reward_distributor.clone().unwrap();

    // log!(env, "Deployed Token State {:?}", token);

    let asset_yield_distributor_client =
        AssetYieldDistributorClient::new(env, &asset_yield_distributor);
    assert_eq!(asset_yield_distributor_client.version(), 1);

    const WASM: &[u8] = include_bytes!("../../wasm32v1-none/release/asset_yield_distributor.wasm");
    let new_wasm_hash = env.deployer().upload_contract_wasm(WASM);

    assert_eq!(
        asset_yield_distributor_client
            .try_upgrade(&system.unauthorized_user, &new_wasm_hash)
            .is_err(),
        true
    );
    asset_yield_distributor_client.upgrade(&system.admin, &new_wasm_hash);
    assert_eq!(asset_yield_distributor_client.version(), 2);

    asset_yield_distributor_client.upgrade(&system.admin, &new_wasm_hash);
    assert_eq!(asset_yield_distributor_client.version(), 3);

    register_client.revoke_role(
        &system.admin,
        &system.admin,
        &String::from_str(env, UPGRADER_ROLE),
    );
    assert_eq!(
        asset_yield_distributor_client
            .try_upgrade(&system.admin, &new_wasm_hash)
            .is_err(),
        true
    );
    assert_eq!(asset_yield_distributor_client.version(), 3);
    assert_eq!(asset_yield_distributor_client.fetch_total_supply(), 0);
    asset_yield_distributor_client.upgrade(&system.treasury, &new_wasm_hash);
}

#[test]
fn test_stbl_core_upgrade_call() {
    let system = TestIntegratedSystem::deploy();
    let env = &system.env;

    let core_client = StblCoreClient::new(&env, &system.core);
    assert_eq!(core_client.version(), 1);

    const WASM: &[u8] = include_bytes!("../../wasm32v1-none/release/stbl_core.wasm");
    let new_wasm_hash = env.deployer().upload_contract_wasm(WASM);

    assert_eq!(
        core_client
            .try_upgrade(&system.unauthorized_user, &new_wasm_hash)
            .is_err(),
        true
    );
    assert_eq!(
        core_client
            .try_upgrade(&system.admin, &new_wasm_hash)
            .is_err(),
        true
    );

    core_client.grant_role(
        &system.admin,
        &system.alice,
        &String::from_str(&env, UPGRADER_ROLE),
    );
    core_client.upgrade(&system.alice, &new_wasm_hash);
    assert_eq!(core_client.version(), 2);

    core_client.upgrade(&system.alice, &new_wasm_hash);
    assert_eq!(core_client.version(), 3);
}
