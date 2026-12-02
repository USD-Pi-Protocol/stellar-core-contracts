//! A blocked NFT (e.g. one used for USDY <> USST <> USDC <> USDY looping)
//! must be excluded from yield distribution: it must not accrue rewards while
//! blocked, and its share must go to the remaining active positions.
use airdrop_asset_issuer::AssetIssuer;
use integration_tests::TestIntegratedSystem;
use soroban_sdk::testutils::{Ledger, LedgerInfo};
use soroban_sdk::{vec, Address, Bytes, String, Vec};
use stbl_core_interfaces::access_control::AccessControlClient;
use stbl_core_interfaces::yld_token::YldTokenClient;
use stbl_core_interfaces::{
    asset_issuer::AssetIssuerClient, stbl_token::StblTokenClient,
    yield_distributor::YieldDistributorClient,
};
use stbl_core_types::YD_ROLE;

const DECIMALS: u32 = 6;

struct Setup {
    system: TestIntegratedSystem,
    token: Address,
    issuer: Address,
    distributor: Address,
    alice_id: u32,
    bob_id: u32,
}

fn setup() -> Setup {
    let system = TestIntegratedSystem::deploy();
    let env = &system.env;
    let register_client = register::StblRegisterClient::new(env, &system.registry);
    let token = env.register(
        usst_token::UsstToken,
        (system.admin.clone(), Some(DECIMALS)),
    );
    system.grant_minting_access(&token, &system.admin);
    let asset_id = register_client.add_asset(
        &system.admin,
        &String::from_str(env, "BenJi"),
        &String::from_str(env, "Airdrop-backed DPT asset"),
        &1,
        &4,
        &true,
    );
    let (rwa_oracle, rwa_oracle_client) =
        system.deploy_usdy_oracle(&token, 1_000_000_000, 9, 2_592_000);
    system.update_usdy_price(&rwa_oracle_client, 1_000_000_000);
    let oracle = env.register(
        asset_oracle::AssetOracle,
        (system.admin.clone(), rwa_oracle.clone(), &9u32, &2592000u64),
    );
    asset_oracle::AssetOracleClient::new(env, &oracle).setup_asset(&system.admin, &token);
    let issuer = env.register(
        AssetIssuer,
        (system.admin.clone(), system.registry.clone(), asset_id),
    );
    AccessControlClient::new(env, &issuer).grant_role(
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
            token.clone(),
            issuer.clone(),
            distributor.clone(),
            oracle.clone(),
        ],
        &10,
        &u128::pow(10, 24),
        &fees,
        &10800,
        &0,
        &Bytes::new(env),
    );
    // Issuer must be able to disable NFTs on the YLD token
    system.grant_issuer_role(&system.yld, &system.admin);

    system.mint_tokens_to_user(&token, &system.admin, Some(u128::pow(10, DECIMALS + 6)));
    system.mint_tokens(&token);

    let token_client = StblTokenClient::new(env, &token);
    let issuer_client = AssetIssuerClient::new(env, &issuer);
    let deposit: u128 = 1000 * u128::pow(10, DECIMALS);
    token_client.approve(&system.alice, &issuer, &(deposit as i128), &60);
    let alice_id = issuer_client.deposit(&system.alice, &deposit, &None);
    token_client.approve(&system.bob, &issuer, &(deposit as i128), &60);
    let bob_id = issuer_client.deposit(&system.bob, &deposit, &None);

    Setup {
        system,
        token,
        issuer,
        distributor,
        alice_id,
        bob_id,
    }
}

/// Airdrop yield into the issuer and push it to the distributor.
fn distribute_yield(s: &Setup) {
    let env = &s.system.env;
    let token_client = StblTokenClient::new(env, &s.token);
    token_client.transfer(&s.system.admin, &s.issuer, &(10 * i128::pow(10, DECIMALS)));
    env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + 1,
        timestamp: env.ledger().timestamp() + 5,
        ..env.ledger().get()
    });
    AssetIssuerClient::new(env, &s.issuer).distribute_yield(&s.system.treasury);
}

fn close(a: u128, b: u128) -> bool {
    a.abs_diff(b) <= 10
}

#[test]
fn blocked_nft_receives_no_further_yield_and_forfeits_accrued() {
    let s = setup();
    let env = &s.system.env;
    let dist = YieldDistributorClient::new(env, &s.distributor);
    let yld = YldTokenClient::new(env, &s.system.yld);
    let token_client = StblTokenClient::new(env, &s.token);
    let alice = s.alice_id as u64;
    let bob = s.bob_id as u64;

    let stake = dist.fetch_total_supply() / 2;

    // Round 1: both active, split equally
    distribute_yield(&s);
    let alice_r1 = dist.calculate_rewards_earned(&alice);
    let bob_r1 = dist.calculate_rewards_earned(&bob);
    assert!(alice_r1 > 0);
    assert!(close(alice_r1, bob_r1));

    // Block Alice: disable NFT (no transfers) and exclude it from distribution
    yld.disable_nft(&s.system.admin, &s.alice_id);
    let treasury_before = token_client.balance(&s.system.treasury);
    let forfeited = dist.block_staking(&s.system.admin, &alice, &true);
    assert_eq!(forfeited, alice_r1);
    assert!(token_client.balance(&s.system.treasury) > treasury_before);
    assert_eq!(dist.fetch_total_supply(), stake);
    assert_eq!(dist.fetch_blocked_supply(), stake);
    assert_eq!(dist.calculate_rewards_earned(&alice), 0);
    assert!(!dist.fetch_staking_data(&alice).is_active);

    // Round 2: all yield goes to Bob, nothing to Alice
    let index_before = dist.fetch_reward_index();
    let dist_balance_before = token_client.balance(&s.distributor);
    distribute_yield(&s);
    let round2_reward = (token_client.balance(&s.distributor) - dist_balance_before) as u128;
    assert!(dist.fetch_reward_index() > index_before);
    assert_eq!(dist.calculate_rewards_earned(&alice), 0);
    let bob_r2 = dist.calculate_rewards_earned(&bob) - bob_r1;
    assert!(
        close(bob_r2, round2_reward),
        "bob r2 {} vs distributed {}",
        bob_r2,
        round2_reward
    );

    // Alice cannot claim, Bob can
    assert!(dist.try_claim(&s.system.alice, &alice).is_err());
    assert!(dist.claim(&s.system.bob, &bob) > 0);

    // Treasury cannot sweep while a blocked position still exists
    assert!(dist
        .try_withdraw_excess_rewards(&s.system.treasury)
        .is_err());

    // Blocking twice fails, non-admin cannot block
    assert!(dist
        .try_block_staking(&s.system.admin, &alice, &true)
        .is_err());
    assert!(dist
        .try_block_staking(&s.system.unauthorized_user, &bob, &true)
        .is_err());
}

#[test]
fn block_without_forfeit_keeps_prior_rewards_and_unblock_resumes() {
    let s = setup();
    let env = &s.system.env;
    let dist = YieldDistributorClient::new(env, &s.distributor);
    let alice = s.alice_id as u64;
    let bob = s.bob_id as u64;
    let stake = dist.fetch_total_supply() / 2;

    distribute_yield(&s);
    let alice_r1 = dist.calculate_rewards_earned(&alice);

    assert_eq!(dist.block_staking(&s.system.admin, &alice, &false), 0);
    assert_eq!(dist.calculate_rewards_earned(&alice), alice_r1);

    // Yield while blocked: Alice gets nothing new
    distribute_yield(&s);
    assert_eq!(dist.calculate_rewards_earned(&alice), alice_r1);

    // Unblock: still nothing from the blocked period
    assert!(dist
        .try_unblock_staking(&s.system.unauthorized_user, &alice)
        .is_err());
    dist.unblock_staking(&s.system.admin, &alice);
    assert!(dist.try_unblock_staking(&s.system.admin, &alice).is_err());
    assert_eq!(dist.calculate_rewards_earned(&alice), alice_r1);
    assert_eq!(dist.fetch_total_supply(), 2 * stake);
    assert_eq!(dist.fetch_blocked_supply(), 0);

    // Next round is split equally again
    let bob_before = dist.calculate_rewards_earned(&bob);
    distribute_yield(&s);
    let alice_r3 = dist.calculate_rewards_earned(&alice) - alice_r1;
    let bob_r3 = dist.calculate_rewards_earned(&bob) - bob_before;
    assert!(close(alice_r3, bob_r3));

    // Alice can claim her pre-block + post-unblock rewards
    assert_eq!(dist.claim(&s.system.alice, &alice), alice_r1 + alice_r3);
}
