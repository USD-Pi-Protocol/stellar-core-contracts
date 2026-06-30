use airdrop_asset_issuer::{AssetIssuer, AssetIssuerClient};
use integration_tests::TestIntegratedSystem;
use soroban_sdk::testutils::{Ledger, LedgerInfo};
use soroban_sdk::{vec, Bytes, String, Vec};
use stbl_core_interfaces::vault::VaultClient;
use stbl_core_interfaces::{
    stbl_token::StblTokenClient, usst_token::UsstTokenClient, yld_token::YldTokenClient,
};

#[test]
fn test_dlt_holder_escapes_expiry_confiscation_using_fee_reserves() {
    let system = TestIntegratedSystem::deploy();
    let env = &system.env;
    let register_client = register::StblRegisterClient::new(env, &system.registry);
    let benji_decimals: u32 = 6;
    let benji_token = env.register(
        usst_token::UsstToken,
        (system.admin.clone(), Some(benji_decimals)),
    );
    let benji_token_client = StblTokenClient::new(env, &benji_token);
    system.grant_minting_access(&benji_token, &system.admin);
    let asset_name = String::from_str(env, "BenJi");
    let description = String::from_str(env, "Franklin OnChain U.S. Government Money Fund");
    let asset_id =
        register_client.add_asset(&system.admin, &asset_name, &description, &1, &4, &true);
    let (rwa_oracle, rwa_oracle_client) =
        system.deploy_usdy_oracle(&benji_token, 1_000_000_000, 9, 2_592_000);
    system.update_usdy_price(&rwa_oracle_client, 1_000_000_000 as i128);
    let oracle = env.register(
        asset_oracle::AssetOracle,
        (
            system.admin.clone(),
            rwa_oracle.clone(),
            &9u32,
            &2_592_000u64,
        ),
    );
    asset_oracle::AssetOracleClient::new(env, &oracle).setup_asset(&system.admin, &benji_token);
    let issuer = env.register(
        AssetIssuer,
        (system.admin.clone(), system.registry.clone(), asset_id),
    );
    let distributor = env.register(
        asset_yield_distributor::AssetYieldDistributor,
        (system.admin.clone(), system.registry.clone(), asset_id),
    );
    let deposit_fee_10_percent = 100_000_000u128;
    let duration = 86_400u64;
    let fees: Vec<u128> = vec![env, deposit_fee_10_percent, 0, 0, 0];
    register_client.setup_asset(
        &system.admin,
        &asset_id,
        &vec![
            env,
            benji_token.clone(),
            issuer.clone(),
            distributor.clone(),
            oracle.clone(),
        ],
        &0,
        &u128::pow(10, 24),
        &fees,
        &duration,
        &0,
        &Bytes::new(env),
    );
    let asset_issuer = AssetIssuerClient::new(env, &issuer);
    let asset_vault_client = VaultClient::new(env, &issuer);
    let yld = YldTokenClient::new(env, &system.yld);
    let usst = UsstTokenClient::new(env, &system.usst);
    let deposit_amount = 1_000u128 * u128::pow(10, benji_decimals);
    system.mint_tokens_to_user(&benji_token, &system.alice, Some(deposit_amount));
    system.mint_tokens_to_user(&benji_token, &system.bob, Some(deposit_amount));
    benji_token_client.approve(
        &system.alice,
        &issuer,
        &(deposit_amount as i128),
        &(env.ledger().sequence() + 100),
    );
    benji_token_client.approve(
        &system.bob,
        &issuer,
        &(deposit_amount as i128),
        &(env.ledger().sequence() + 100),
    );
    let alice_token_id = asset_issuer.deposit(&system.alice, &deposit_amount, &None);
    let _bob_token_id = asset_issuer.deposit(&system.bob, &deposit_amount, &None);
    let vault_after_deposits = asset_vault_client.fetch_vault_data();
    assert_eq!(
        vault_after_deposits.deposit_fees,
        200u128 * u128::pow(10, 18)
    );
    assert_eq!(
        vault_after_deposits.deposit_value_usd,
        1_800u128 * u128::pow(10, 18)
    );

    env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + 1,
        timestamp: env.ledger().timestamp() + 5,
        ..env.ledger().get()
    });
    system.update_usdy_price(&rwa_oracle_client, 950_000_000 as i128);
    // Correct fee-excluded solvency would fail:
    // collateral excluding the 200 fee tokens is worth 1,710, below 1,800 liabilities.
    let fee_excluded_balance_value = 1_710u128 * u128::pow(10, 18);
    let full_balance_value = 1_900u128 * u128::pow(10, 18);
    assert!(fee_excluded_balance_value < vault_after_deposits.deposit_value_usd);
    assert!(full_balance_value >= vault_after_deposits.deposit_value_usd);
    // Current code lets Alice withdraw before expiry by counting fee reserves.
    yld.approve(
        &system.alice,
        &system.core,
        &alice_token_id,
        &(env.ledger().sequence() + 100),
    );
    usst.approve(
        &system.alice,
        &system.core,
        &i128::MAX,
        &(env.ledger().sequence() + 100),
    );
    println!("Alice Withdraw Approval Granted");
    println!("Bob Withdraw Approval Granted");
    let alice_asset_before = benji_token_client.balance(&system.alice);
    assert_eq!(
        asset_issuer
            .try_withdraw(&system.alice, &alice_token_id, &None)
            .is_err(),
        true
    );
    println!("Alice Withdrawal Not Executed");
    assert_eq!(
        benji_token_client.balance(&system.alice),
        alice_asset_before
    );
}

#[test]
fn test_dpt_withdraw_can_consume_fee_reserves_as_collateral() {
    let system = TestIntegratedSystem::deploy();
    let env = &system.env;
    let register_client = register::StblRegisterClient::new(env, &system.registry);
    let benji_decimals: u32 = 6;
    let benji_token = env.register(
        usst_token::UsstToken,
        (system.admin.clone(), Some(benji_decimals)),
    );
    let benji_token_client = StblTokenClient::new(env, &benji_token);
    system.grant_minting_access(&benji_token, &system.admin);
    let asset_name = String::from_str(env, "BenJi");
    let description = String::from_str(
        env,
        "Franklin OnChain U.S. Government Money
Fund",
    );
    let asset_id =
        register_client.add_asset(&system.admin, &asset_name, &description, &1, &4, &true);
    let (rwa_oracle, rwa_oracle_client) =
        system.deploy_usdy_oracle(&benji_token, 1_000_000_000, 9, 2_592_000);
    system.update_usdy_price(&rwa_oracle_client, 1_000_000_000 as i128);
    let oracle = env.register(
        asset_oracle::AssetOracle,
        (
            system.admin.clone(),
            rwa_oracle.clone(),
            &9u32,
            &2_592_000u64,
        ),
    );
    asset_oracle::AssetOracleClient::new(env, &oracle).setup_asset(&system.admin, &benji_token);
    let issuer = env.register(
        AssetIssuer,
        (system.admin.clone(), system.registry.clone(), asset_id),
    );
    let distributor = env.register(
        asset_yield_distributor::AssetYieldDistributor,
        (system.admin.clone(), system.registry.clone(), asset_id),
    );
    let deposit_fee_10_percent = 100_000_000u128;
    let fees: Vec<u128> = vec![env, deposit_fee_10_percent, 0, 0, 0];
    register_client.setup_asset(
        &system.admin,
        &asset_id,
        &vec![
            env,
            benji_token.clone(),
            issuer.clone(),
            distributor.clone(),
            oracle.clone(),
        ],
        &0,
        &u128::pow(10, 24),
        &fees,
        &86_400,
        &0,
        &Bytes::new(env),
    );
    let asset_issuer = AssetIssuerClient::new(env, &issuer);
    let asset_vault_client = VaultClient::new(env, &issuer);
    let yld = YldTokenClient::new(env, &system.yld);
    let usst = UsstTokenClient::new(env, &system.usst);
    let deposit_amount = 1_000u128 * u128::pow(10, benji_decimals);
    system.mint_tokens_to_user(&benji_token, &system.alice, Some(deposit_amount));
    benji_token_client.approve(
        &system.alice,
        &issuer,
        &(deposit_amount as i128),
        &(env.ledger().sequence() + 100),
    );
    let token_id = asset_issuer.deposit(&system.alice, &deposit_amount, &None);
    let vault_after_deposit = asset_vault_client.fetch_vault_data();
    let fee_reserve_raw = 100u128 * u128::pow(10, benji_decimals);
    assert_eq!(
        vault_after_deposit.deposit_fees,
        100u128 * u128::pow(10, 18)
    );
    assert_eq!(
        vault_after_deposit.deposit_value_usd,
        900u128 * u128::pow(10, 18)
    );
    env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + 1,
        timestamp: env.ledger().timestamp() + 5,
        ..env.ledger().get()
    });
    system.update_usdy_price(&rwa_oracle_client, 950_000_000 as i128);
    let full_balance_value = 950u128 * u128::pow(10, 18);
    let fee_excluded_balance_value = 855u128 * u128::pow(10, 18);
    assert!(fee_excluded_balance_value < vault_after_deposit.deposit_value_usd);
    assert!(full_balance_value >= vault_after_deposit.deposit_value_usd);
    yld.approve(
        &system.alice,
        &system.core,
        &token_id,
        &(env.ledger().sequence() + 100),
    );
    usst.approve(
        &system.alice,
        &system.core,
        &i128::MAX,
        &(env.ledger().sequence() + 100),
    );
    println!("Alice Withdraw Aprroval Granted");
    assert_eq!(
        asset_issuer
            .try_withdraw(&system.alice, &token_id, &None)
            .is_err(),
        true
    );
    println!("Alice Withdrawal Execution Blocked");
    let issuer_balance_after_withdraw = benji_token_client.balance(&issuer) as u128;
    assert!(issuer_balance_after_withdraw > fee_reserve_raw);
    asset_issuer.withdraw_fees(&system.treasury);
}
