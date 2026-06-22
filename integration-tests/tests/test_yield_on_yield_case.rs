use airdrop_asset_issuer::AssetIssuer;
use integration_tests::TestIntegratedSystem;
use soroban_sdk::testutils::{Ledger, LedgerInfo};
use soroban_sdk::{vec, Address, Bytes, Env, String, Vec};
use stbl_core_interfaces::access_control::AccessControlClient;
use stbl_core_interfaces::usst_token::UsstTokenClient;
use stbl_core_interfaces::yld_token::YldTokenClient;
use stbl_core_interfaces::{
    asset_issuer::AssetIssuerClient, stbl_token::StblTokenClient,
    yield_distributor::YieldDistributorClient,
};
use stbl_core_types::YD_ROLE;

fn distribute_airdrop(env: &Env, caller: &Address, token: &Address, addresses: Vec<Address>) {
    let token_client = StblTokenClient::new(env, token);
    for each in &addresses {
        let balance_now = token_client.balance(&each);
        if balance_now == 0 {
            continue;
        }
        let airdrop_amount = balance_now / 1000;
        token_client.transfer(caller, &each, &airdrop_amount);
    }
}

#[test]
fn test_yield_on_yield_scenario() {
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
        &0,
        &Bytes::new(env),
    );
    let distributor_client = YieldDistributorClient::new(env, &distributor);
    let asset_issuer_client = AssetIssuerClient::new(env, &issuer);
    let yld = YldTokenClient::new(env, &system.yld);
    let usst = UsstTokenClient::new(env, &system.usst);
    assert_eq!(distributor_client.fetch_total_supply(), 0);
    assert_eq!(distributor_client.fetch_reward_index(), 0);
    let excess_reward_amount: i128 = (100u128 * u128::pow(10, benji_decimals)) as i128;
    system.mint_tokens_to_user(
        &benji_token,
        &system.admin,
        Some(u128::pow(10, benji_decimals + 6)),
    );

    system.mint_tokens(&benji_token);
    // Depsoit Using Alice Account
    let deposit_amount: u128 = u128::from(1000u128) * u128::pow(10, benji_decimals);

    benji_token_client.approve(&system.alice, &issuer, &(deposit_amount as i128), &60);
    let alice_token_id = asset_issuer_client.deposit(&system.alice, &deposit_amount, &None);
    println!("After Deposit");
    report_balances(
        env,
        &benji_token,
        vec![
            env,
            issuer.clone(),
            distributor.clone(),
            system.treasury.clone(),
        ],
    );

    let distributor_balance_before = benji_token_client.balance(&distributor);
    let issuer_balance_before = benji_token_client.balance(&issuer);
    distribute_airdrop(
        env,
        &system.admin,
        &benji_token,
        vec![env, distributor.clone(), issuer.clone()],
    );
    println!("After AirDrop");
    report_balances(
        env,
        &benji_token,
        vec![
            env,
            issuer.clone(),
            distributor.clone(),
            system.treasury.clone(),
        ],
    );

    let distributor_balance_after = benji_token_client.balance(&distributor);
    let issuer_balance_after = benji_token_client.balance(&issuer);
    assert_eq!(distributor_balance_after, distributor_balance_before);
    assert!(issuer_balance_after > issuer_balance_before);
    let yield_amount = issuer_balance_after - issuer_balance_before;
    system.env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + 1u32,
        timestamp: env.ledger().timestamp() + 5,
        ..system.env.ledger().get()
    });
    let distributor_balance_before = benji_token_client.balance(&distributor);
    asset_issuer_client.distribute_yield(&system.treasury);
    let distributor_balance_after = benji_token_client.balance(&distributor);
    assert!(distributor_balance_after > distributor_balance_before);
    println!("After Distribute Yield");
    report_balances(
        env,
        &benji_token,
        vec![
            env,
            issuer.clone(),
            distributor.clone(),
            system.treasury.clone(),
        ],
    );

    benji_token_client.transfer(&system.admin, &distributor, &excess_reward_amount);
    assert_eq!(
        distributor_client
            .try_withdraw_excess_rewards(&system.treasury)
            .is_err(),
        true
    );
    println!("After Direct Excess Amount Transfer");
    report_balances(
        env,
        &benji_token,
        vec![
            env,
            issuer.clone(),
            distributor.clone(),
            system.treasury.clone(),
        ],
    );

    let distributor_balance_final = benji_token_client.balance(&distributor);
    let treasury_balance = benji_token_client.balance(&system.treasury);

    let diff = distributor_balance_final.abs_diff(excess_reward_amount + yield_amount);
    // diff should be less then significant amount
    // If decimals 18, then 1000000, if decimals 6 then 100
    assert!(diff < u128::pow(10, benji_decimals / 3));
    assert_eq!(treasury_balance, 0i128);

    let distributor_balance_before = benji_token_client.balance(&distributor);
    let issuer_balance_before = benji_token_client.balance(&issuer);
    distribute_airdrop(
        env,
        &system.admin,
        &benji_token,
        vec![env, distributor.clone(), issuer.clone()],
    );
    println!("After AirDrop");
    report_balances(
        env,
        &benji_token,
        vec![
            env,
            issuer.clone(),
            distributor.clone(),
            system.treasury.clone(),
        ],
    );

    system.env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + 1u32,
        timestamp: env.ledger().timestamp() + 5,
        ..system.env.ledger().get()
    });
    asset_issuer_client.distribute_yield(&system.treasury);
    println!("After Second Distribute Yield");
    report_balances(
        env,
        &benji_token,
        vec![
            env,
            issuer.clone(),
            distributor.clone(),
            system.treasury.clone(),
        ],
    );
    let distributor_balance_after = benji_token_client.balance(&distributor);
    let issuer_balance_after = benji_token_client.balance(&issuer);
    assert!(distributor_balance_after > distributor_balance_before);
    assert_eq!(issuer_balance_after, issuer_balance_before);

    yld.approve(
        &system.alice,
        &system.core,
        &alice_token_id,
        &(system.env.ledger().sequence() + 5),
    );
    usst.approve(
        &system.alice,
        &system.core,
        &(i128::MAX),
        &(system.env.ledger().sequence() + 5),
    );
    distributor_client.claim(&system.alice, &(alice_token_id as u64));
    println!("After Yield Claim");
    report_balances(
        env,
        &benji_token,
        vec![
            env,
            issuer.clone(),
            distributor.clone(),
            system.treasury.clone(),
        ],
    );
    asset_issuer_client.withdraw(&system.alice, &alice_token_id, &None);
    println!("After Stake Withdraw");
    report_balances(
        env,
        &benji_token,
        vec![
            env,
            issuer.clone(),
            distributor.clone(),
            system.treasury.clone(),
        ],
    );

    let distributor_balance_before = benji_token_client.balance(&distributor);
    let issuer_balance_before = benji_token_client.balance(&issuer);
    let treasury_balance_before = benji_token_client.balance(&system.treasury);

    distributor_client.withdraw_excess_rewards(&system.treasury);
    println!("After Withdraw Excess Rewards");
    report_balances(
        env,
        &benji_token,
        vec![
            env,
            issuer.clone(),
            distributor.clone(),
            system.treasury.clone(),
        ],
    );
    let fees = asset_issuer_client.fetch_vault_data();
    let total_fees = fees.deposit_fees + fees.withdraw_fees + fees.yield_fees + fees.insurance_fees;
    let total_fees = total_fees / u128::pow(10, 18 - benji_decimals);
    let distributor_balance_after = benji_token_client.balance(&distributor);
    let issuer_balance_after = benji_token_client.balance(&issuer);
    let treasury_balance_after = benji_token_client.balance(&system.treasury);
    assert!(distributor_balance_before > 0i128);
    assert_eq!(distributor_balance_after, 0i128);
    assert_eq!(issuer_balance_after, issuer_balance_before);
    assert!(issuer_balance_after > total_fees as i128);
    assert_eq!(treasury_balance_before, 0i128);

    assert_eq!(treasury_balance_after, distributor_balance_before);
}

fn report_balances(env: &Env, token: &Address, addresses: Vec<Address>) {
    let token_client = StblTokenClient::new(env, token);
    for each in &addresses {
        let balance_now = token_client.balance(&each);

        println!("Balance {:?} => {balance_now}", each);
    }
}
