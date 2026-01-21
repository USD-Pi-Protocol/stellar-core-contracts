use integration_tests::TestIntegratedSystem;
use soroban_sdk::String;

use stbl_core::StblCoreClient;
use stbl_core_types::asset_definition::YLDMetadata;

#[test]
#[should_panic(expected = "STBL_UnauthorizedIssuer")]
fn test_invalid_auth_core_put_function_fails() {
    let system = TestIntegratedSystem::deploy();
    let env = &system.env;

    let register_client = register::StblRegisterClient::new(env, &system.registry);

    let asset_name: String = String::from_str(&env, "BenJi");
    let description: String = String::from_str(&env, "Franklin OnChain U.S. Government Money Fund");
    // 1️⃣ Add asset
    let asset_id: u64 =
        register_client.add_asset(&system.admin, &asset_name, &description, &1, &1, &true);
    assert_eq!(asset_id, 1);

    let core_client = StblCoreClient::new(env, &system.core);

    let mut yld_metadata: YLDMetadata = YLDMetadata::default(env);
    yld_metadata.asset_id = asset_id;
    core_client.put(&system.admin, &system.alice, &yld_metadata);
}

#[test]
#[should_panic(expected = "STBL_UnauthorizedIssuer")]
fn test_invalid_auth_core_exit_function_fails() {
    let system = TestIntegratedSystem::deploy();
    let env = &system.env;

    let register_client = register::StblRegisterClient::new(env, &system.registry);

    let asset_name: String = String::from_str(&env, "BenJi");
    let description: String = String::from_str(&env, "Franklin OnChain U.S. Government Money Fund");
    // 1️⃣ Add asset
    let asset_id: u64 =
        register_client.add_asset(&system.admin, &asset_name, &description, &1, &1, &true);
    assert_eq!(asset_id, 1);

    let core_client = StblCoreClient::new(env, &system.core);

    let mut yld_metadata: YLDMetadata = YLDMetadata::default(env);
    yld_metadata.asset_id = asset_id;
    core_client.exit(&system.admin, &asset_id, &system.alice, &0, &0);
}
