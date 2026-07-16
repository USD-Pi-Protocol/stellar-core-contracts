use integration_tests::TestIntegratedSystem;
use peg_fee_manager::{PegFeeManager, PegFeeManagerClient};
use register::StblRegisterClient;
use soroban_sdk::{vec, Bytes, String, Vec};
use stbl_core_types::REGISTER_ROLE;

/// Adds + sets up a minimal ERC721-typed asset directly on the Register
/// (bypassing token/issuer/oracle deployment, which PegFeeManager never
/// touches) so we can exercise fee updates across several asset classes at
/// once with distinct cut/insurance/yield fee combinations.
fn add_enabled_asset(
    system: &TestIntegratedSystem,
    register_client: &StblRegisterClient<'_>,
    cut: u128,
    deposit_fee: u128,
    withdraw_fee: u128,
    yield_fee: u128,
    insurance_fee: u128,
) -> u64 {
    let env = &system.env;
    let name = String::from_str(env, "Asset");
    let desc = String::from_str(env, "Test asset");

    // asset_type = 2 (ERC721) skips the token.decimals() cross-call that
    // ERC20 setup requires, so dummy addresses are sufficient here.
    let id = register_client.add_asset(&system.admin, &name, &desc, &2, &1u32, &false);

    let addrs = vec![
        env,
        system.admin.clone(),
        system.admin.clone(),
        system.admin.clone(),
        system.admin.clone(),
    ];
    let fees: Vec<u128> = vec![env, deposit_fee, withdraw_fee, yield_fee, insurance_fee];

    register_client.setup_asset(
        &system.admin,
        &id,
        &addrs,
        &cut,
        &1_000_000u128,
        &fees,
        &1_000u64,
        &100u64,
        &Bytes::new(env),
    );
    id
}

#[test]
fn test_update_fees_across_asset_classes() {
    let system = TestIntegratedSystem::deploy();
    let env = &system.env;

    let register_client = StblRegisterClient::new(env, &system.registry);

    let peg_fee_manager_id =
        env.register(PegFeeManager, (system.admin.clone(), system.registry.clone()));
    let peg_fee_manager_client = PegFeeManagerClient::new(env, &peg_fee_manager_id);

    // PegFeeManager must hold REGISTER_ROLE on the Register to push
    // set_fees calls -- an operational grant made by the Register's admin.
    register_client.grant_role(
        &system.admin,
        &peg_fee_manager_id,
        &String::from_str(env, REGISTER_ROLE),
    );

    // Two Enabled assets with different existing yield/insurance fees.
    let asset_a = add_enabled_asset(&system, &register_client, 0, 10, 10, 5, 5);
    let asset_b = add_enabled_asset(&system, &register_client, 0, 20, 20, 7, 7);

    // A Disabled asset -- must be skipped and left untouched.
    let asset_disabled = add_enabled_asset(&system, &register_client, 0, 10, 10, 0, 0);
    register_client.disable_asset(&system.admin, &asset_disabled);

    // An asset whose existing cut + insurance already consume most of the
    // FEES_CONSTANT budget, so the new uniform fees would push it over --
    // must be skipped and left untouched.
    let asset_over_cap =
        add_enabled_asset(&system, &register_client, 400_000_000, 100_000_000, 100_000_000, 0, 400_000_000);

    peg_fee_manager_client.update_fees(&system.admin, &300_000_000u128, &200_000_000u128);

    let a = register_client.fetch_asset_data(&asset_a).unwrap();
    assert_eq!(a.deposit_fees, 300_000_000);
    assert_eq!(a.withdraw_fees, 200_000_000);
    assert_eq!(a.yield_fees, 5);
    assert_eq!(a.insurance_fees, 5);

    let b = register_client.fetch_asset_data(&asset_b).unwrap();
    assert_eq!(b.deposit_fees, 300_000_000);
    assert_eq!(b.withdraw_fees, 200_000_000);
    assert_eq!(b.yield_fees, 7);
    assert_eq!(b.insurance_fees, 7);

    let disabled = register_client.fetch_asset_data(&asset_disabled).unwrap();
    assert_eq!(disabled.deposit_fees, 10);
    assert_eq!(disabled.withdraw_fees, 10);

    let over_cap = register_client.fetch_asset_data(&asset_over_cap).unwrap();
    assert_eq!(over_cap.deposit_fees, 100_000_000);
    assert_eq!(over_cap.withdraw_fees, 100_000_000);
}

#[test]
fn test_update_fees_rejects_non_default_admin_caller() {
    let system = TestIntegratedSystem::deploy();
    let env = &system.env;

    let register_client = StblRegisterClient::new(env, &system.registry);
    let peg_fee_manager_id =
        env.register(PegFeeManager, (system.admin.clone(), system.registry.clone()));
    let peg_fee_manager_client = PegFeeManagerClient::new(env, &peg_fee_manager_id);

    register_client.grant_role(
        &system.admin,
        &peg_fee_manager_id,
        &String::from_str(env, REGISTER_ROLE),
    );

    assert_eq!(
        peg_fee_manager_client
            .try_update_fees(&system.unauthorized_user, &100u128, &100u128)
            .is_err(),
        true
    );

    // Even Alice, who has no role on PegFeeManager, must be rejected.
    assert_eq!(
        peg_fee_manager_client
            .try_update_fees(&system.alice, &100u128, &100u128)
            .is_err(),
        true
    );
}

#[test]
fn test_update_fees_missing_register_role_reverts() {
    let system = TestIntegratedSystem::deploy();
    let env = &system.env;

    let register_client = StblRegisterClient::new(env, &system.registry);
    let peg_fee_manager_id =
        env.register(PegFeeManager, (system.admin.clone(), system.registry.clone()));
    let peg_fee_manager_client = PegFeeManagerClient::new(env, &peg_fee_manager_id);

    // Intentionally skip granting REGISTER_ROLE to PegFeeManager on Register.
    let _ = add_enabled_asset(&system, &register_client, 0, 10, 10, 5, 5);

    assert_eq!(
        peg_fee_manager_client
            .try_update_fees(&system.admin, &20u128, &20u128)
            .is_err(),
        true
    );
}
