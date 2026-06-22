use airdrop_asset_issuer::AssetIssuer;
use integration_tests::TestIntegratedSystem;
use soroban_sdk::testutils::{Ledger, LedgerInfo};
use soroban_sdk::{vec, Bytes, String, Vec};
use stbl_core_interfaces::access_control::AccessControlClient;
use stbl_core_interfaces::vault::VaultClient;
use stbl_core_interfaces::{
    stbl_token::StblTokenClient, yield_distributor::YieldDistributorClient,
};
use stbl_core_types::YD_ROLE;

#[test]
fn test_zero_stake_airdrop_distribution_strands_rewards() {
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
    let description = String::from_str(env, "Airdrop-backed DPT asset");
    let asset_id =
        register_client.add_asset(&system.admin, &asset_name, &description, &1, &4, &true);
    let (rwa_oracle, rwa_oracle_client) =
        system.deploy_usdy_oracle(&benji_token, 1_000_000_000, 9, 2_592_000);
    system.update_usdy_price(&rwa_oracle_client, 1_000_000_000 as i128);
    let oracle = env.register(
        asset_oracle::AssetOracle,
        (system.admin.clone(), rwa_oracle.clone(), &9u32, &2592000u64),
    );
    asset_oracle::AssetOracleClient::new(env, &oracle).setup_asset(&system.admin, &benji_token);
    let issuer = env.register(
        AssetIssuer,
        (system.admin.clone(), system.registry.clone(), asset_id),
    );
    let issuer_access_control_client = AccessControlClient::new(env, &issuer);
    issuer_access_control_client.grant_role(
        &system.admin,
        &system.treasury,
        &String::from_str(env, YD_ROLE),
    );
    let distributor = env.register(
        asset_yield_distributor::AssetYieldDistributor,
        (system.admin.clone(), system.registry.clone(), asset_id),
    );
    let fees: Vec<u128> = vec![env, 10, 10, 10, 10];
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
        &10,
        &u128::pow(10, 24),
        &fees,
        &10800,
        &3600,
        &Bytes::new(env),
    );
    let distributor_client = YieldDistributorClient::new(env, &distributor);
    let asset_vault_client = VaultClient::new(env, &issuer);
    assert_eq!(distributor_client.fetch_total_supply(), 0);
    assert_eq!(distributor_client.fetch_reward_index(), 0);
    let excess_reward_amount: i128 = (100u128 * u128::pow(10, benji_decimals)) as i128;
    system.mint_tokens_to_user(
        &benji_token,
        &system.admin,
        Some(excess_reward_amount as u128),
    );
    benji_token_client.transfer(&system.admin, &issuer, &excess_reward_amount);
    let distributor_balance_before = benji_token_client.balance(&distributor);
    assert_eq!(distributor_balance_before, 0i128);
    env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + (3605 / 5) as u32,
        timestamp: env.ledger().timestamp() + 3605,
        ..env.ledger().get()
    });
    asset_vault_client.distribute_yield(&system.treasury);
    let distributor_balance_after = benji_token_client.balance(&distributor);
    assert!(distributor_balance_after > distributor_balance_before);
    assert_eq!(distributor_client.fetch_total_supply(), 0);
    assert_eq!(distributor_client.fetch_reward_index(), 0);

    distributor_client.withdraw_excess_rewards(&system.treasury);

    let distributor_balance_final = benji_token_client.balance(&distributor);
    let treasury_balance = benji_token_client.balance(&system.treasury);

    assert_eq!(distributor_balance_final, 0i128);
    assert_eq!(treasury_balance, distributor_balance_after);
}
