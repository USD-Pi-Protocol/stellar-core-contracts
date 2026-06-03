use airdrop_asset_issuer::{AssetIssuer, AssetIssuerClient};
use integration_tests::TestIntegratedSystem;
use soroban_sdk::testutils::{Ledger, LedgerInfo};
use soroban_sdk::{vec, Bytes, String, Vec};
use stbl_core_interfaces::vault::VaultClient;
use stbl_core_interfaces::{
    oracle::ExternalOracleClient, stbl_token::StblTokenClient, yld_token::YldTokenClient,
};
use stbl_core_types::asset_definition::{AssetType, ContractType};

#[test]
fn test_h2_and_l5_issues() {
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

    let contract_type: u32 = ContractType::DLT.get_code();
    let asset_type: u32 = AssetType::ERC20.get_code();
    let asset_id = register_client.add_asset(
        &system.admin,
        &asset_name,
        &description,
        &asset_type,
        &contract_type,
        &true,
    );
    let rwa_oracle = env.register(rwa_oracle::RwaOracle, (system.admin.clone(),));
    let rwa_oracle_client = ExternalOracleClient::new(env, &rwa_oracle);
    rwa_oracle_client.set_price_data(&1_000_000_000);
    let oracle = env.register(
        asset_oracle::AssetOracle,
        (
            system.admin.clone(),
            rwa_oracle.clone(),
            &9u32,
            &2_592_000u64,
        ),
    );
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
    let yield_durtion: u64 = duration / 4;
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
        &yield_durtion,
        &Bytes::new(env),
    );
    system.grant_issuer_role(&system.yld, &issuer);
    let asset_issuer = AssetIssuerClient::new(env, &issuer);
    let asset_vault_client = VaultClient::new(env, &issuer);
    let yld = YldTokenClient::new(env, &system.yld);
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

    println!("Ledger Moving to Make deposit position Expired");
    let move_in_seconds: u32 = duration as u32 * 2;
    env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + move_in_seconds / 5,
        timestamp: env.ledger().timestamp() + move_in_seconds as u64,
        ..env.ledger().get()
    });

    // Validate that YLD state is Expired
    let current_ledger_timestamp: u64 = env.ledger().timestamp();
    let yld_metadata = yld.get_nft_data(&alice_token_id).unwrap();
    let yld_owner_of = yld.owner_of(&alice_token_id);
    assert_eq!(yld_owner_of, system.alice);
    assert_eq!(yld_metadata.is_disabled, false);
    assert_eq!(
        current_ledger_timestamp - yld_metadata.deposit_timestamp > duration,
        true
    );

    // Call Admin Withdraw
    let treasury_before = benji_token_client.balance(&system.treasury);
    asset_issuer.withdraw_expired(&system.treasury, &alice_token_id);
    println!("Admin Called Expired Withdraw on Alice's YLD");
    assert!(benji_token_client.balance(&system.treasury) > treasury_before);

    let yld_metadata = yld.get_nft_data(&alice_token_id).unwrap();
    let yld_owner_of = yld.owner_of(&alice_token_id);
    assert_eq!(yld_owner_of, system.alice);
    assert_eq!(yld_metadata.is_disabled, true);

    assert_eq!(
        yld.try_transfer(&system.alice, &system.bob, &alice_token_id)
            .is_err(),
        true
    );
}
