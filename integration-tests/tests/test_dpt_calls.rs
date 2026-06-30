use airdrop_asset_issuer::{AssetIssuer, AssetIssuerClient};
use integration_tests::TestIntegratedSystem;
use soroban_sdk::testutils::{Ledger, LedgerInfo};
use soroban_sdk::{vec, Bytes, String, Vec};
use stbl_core_interfaces::access_control::AccessControlClient;
use stbl_core_interfaces::vault::VaultClient;
use stbl_core_interfaces::{
    stbl_token::StblTokenClient, usst_token::UsstTokenClient,
    yield_distributor::YieldDistributorClient, yld_token::YldTokenClient,
};
use stbl_core_types::YD_ROLE;

#[test]
fn test_dpt_deposit_yield_and_withdraw_flow() {
    let system = TestIntegratedSystem::deploy();
    let env = &system.env;

    // ======================================================
    // 1. Registry + Asset setup
    // ======================================================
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
    assert_eq!(asset_id, 1);

    // ======================================================
    // 2. Oracle
    // ======================================================
    let (rwa_oracle, rwa_oracle_client) =
        system.deploy_usdy_oracle(&benji_token, 1_000_000_000, 9, 2_592_000);
    let price: u128 = 1_000_000_000;
    system.update_usdy_price(&rwa_oracle_client, price as i128);

    let oracle = env.register(
        asset_oracle::AssetOracle,
        (system.admin.clone(), rwa_oracle.clone(), &9u32, &2592000u64),
    );
    asset_oracle::AssetOracleClient::new(env, &oracle).setup_asset(&system.admin, &benji_token);

    // ======================================================
    // 3. Issuer / Vault / Distributor
    // ======================================================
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

    let vault = issuer.clone();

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

    // ======================================================
    // 4. Initial balances
    // ======================================================
    let asset_issuer = AssetIssuerClient::new(env, &issuer);
    let yld = YldTokenClient::new(env, &system.yld);
    let usst = UsstTokenClient::new(env, &system.usst);

    system.mint_tokens(&benji_token);
    system.mint_tokens_to_user(&benji_token, &system.admin, None);

    system.env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + 1 as u32,
        timestamp: env.ledger().timestamp() + 5,
        ..system.env.ledger().get()
    });
    let deposit_amount: u128 = u128::from(1000u128) * u128::pow(10, benji_decimals);

    benji_token_client.approve(&system.alice, &vault, &(deposit_amount as i128), &60);
    benji_token_client.approve(&system.bob, &vault, &(deposit_amount as i128), &60);

    let treasury_current_balance: i128 = benji_token_client.balance(&system.treasury);
    println!("Treasury Current Balance => {:?}", treasury_current_balance);
    // ======================================================
    // 5. Deposits (Alice + Bob)
    // ======================================================
    let alice_token_id: u32;
    {
        env.cost_estimate().budget().reset_unlimited();
        alice_token_id = asset_issuer.deposit(&system.alice, &deposit_amount, &None);

        let cpu = env.cost_estimate().budget().cpu_instruction_cost();
        let mem = env.cost_estimate().budget().memory_bytes_cost();
        println!("⛽ CPU used   : {}", cpu);
        println!("🧠 Memory used: {}", mem);
        assert!(cpu < 4_000_000, "deposit gas too high");
        assert!(mem < 1000_000, "deposit memory too high");
    }
    let bob_token_id = asset_issuer.deposit(&system.bob, &deposit_amount, &None);

    assert_eq!(alice_token_id, 1);
    assert_eq!(bob_token_id, 2);

    println!("✅ Deposits completed");
    println!("   Alice NFT ID = {}", alice_token_id);
    println!("   Bob   NFT ID = {}", bob_token_id);

    // ======================================================
    // 6. Simulate 2 months of yield
    // ======================================================
    let distributor_client: YieldDistributorClient = YieldDistributorClient::new(env, &distributor);
    let asset_vault_client: VaultClient = VaultClient::new(env, &vault);

    let vault_current_balance: i128 = benji_token_client.balance(&issuer);
    println!("Vault Current Balance => {:?}", vault_current_balance);
    for month in 1..=2 {
        system.env.ledger().set(LedgerInfo {
            sequence_number: env.ledger().sequence() + (3605 / 5) as u32,
            timestamp: env.ledger().timestamp() + 3605 as u64,
            ..system.env.ledger().get()
        });
        let yield_amount: i128 = (u128::from(10u128) * u128::pow(10, benji_decimals)) as i128; // mock yield per month
        benji_token_client.transfer(&system.admin, &issuer, &yield_amount);
        let vault_current_balance: i128 = benji_token_client.balance(&issuer);
        println!("Vault Current Balance => {:?}", vault_current_balance);

        asset_vault_client.distribute_yield(&system.treasury);

        let vault_current_balance: i128 = benji_token_client.balance(&issuer);
        println!("Vault Current Balance => {:?}", vault_current_balance);

        println!("📈 Month {} yield distributed: {}", month, yield_amount);
    }

    // ======================================================
    // 7. Claim yield
    // ======================================================
    let alice_yield = distributor_client.claim(&system.alice, &(alice_token_id as u64));
    let bob_yield = distributor_client.claim(&system.bob, &(bob_token_id as u64));

    println!("💰 Alice claimed yield = {}", alice_yield);
    println!("💰 Bob   claimed yield = {}", bob_yield);
    assert_eq!(alice_yield, 9998999);
    assert_eq!(bob_yield, 9998999);

    assert!(alice_yield > 0);
    assert!(bob_yield > 0);

    // ======================================================
    // 8. Withdraw
    // ======================================================
    let alice_usst_before = usst.balance(&system.alice);
    let bob_usst_before = usst.balance(&system.bob);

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
    asset_issuer.withdraw(&system.alice, &alice_token_id, &None);

    yld.approve(
        &system.bob,
        &system.core,
        &bob_token_id,
        &(system.env.ledger().sequence() + 5),
    );
    usst.approve(
        &system.bob,
        &system.core,
        &(i128::MAX),
        &(system.env.ledger().sequence() + 5),
    );
    asset_issuer.withdraw(&system.bob, &bob_token_id, &None);

    println!("🏁 Withdraw completed");

    assert!(usst.balance(&system.alice) < alice_usst_before);
    assert!(usst.balance(&system.bob) < bob_usst_before);

    // ======================================================
    // 9. Gas / memory report
    // ======================================================
    let cpu = env.cost_estimate().budget().cpu_instruction_cost();
    let mem = env.cost_estimate().budget().memory_bytes_cost();

    println!("⛽ CPU used   : {}", cpu);
    println!("🧠 Memory used: {}", mem);

    assert!(cpu < 5_000_000);
    assert!(mem < 800_000);

    asset_issuer.withdraw_fees(&system.treasury);
    let treasury_current_balance: i128 = benji_token_client.balance(&system.treasury);
    println!("Treasury Current Balance => {:?}", treasury_current_balance);
    assert_eq!(treasury_current_balance, 60i128);
}

#[test]
fn test_dpt_deposit_yield_and_withdraw_flow_with_token_price_two() {
    let system = TestIntegratedSystem::deploy();
    let env = &system.env;

    // ======================================================
    // 1. Registry + Asset setup
    // ======================================================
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
    assert_eq!(asset_id, 1);

    // ======================================================
    // 2. Oracle
    // ======================================================
    let price: u128 = 2_000_000_000;
    let (rwa_oracle, rwa_oracle_client) =
        system.deploy_usdy_oracle(&benji_token, price as i128, 9, 2_592_000);
    system.update_usdy_price(&rwa_oracle_client, price as i128);

    let oracle = env.register(
        asset_oracle::AssetOracle,
        (system.admin.clone(), rwa_oracle.clone(), &9u32, &2592000u64),
    );
    asset_oracle::AssetOracleClient::new(env, &oracle).setup_asset(&system.admin, &benji_token);

    // ======================================================
    // 3. Issuer / Vault / Distributor
    // ======================================================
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

    let vault = issuer.clone();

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

    // ======================================================
    // 4. Initial balances
    // ======================================================
    let asset_issuer = AssetIssuerClient::new(env, &issuer);
    let yld = YldTokenClient::new(env, &system.yld);
    let usst = UsstTokenClient::new(env, &system.usst);

    system.mint_tokens(&benji_token);
    system.mint_tokens_to_user(&benji_token, &system.admin, None);

    system.env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + 1 as u32,
        timestamp: env.ledger().timestamp() + 5,
        ..system.env.ledger().get()
    });
    let deposit_amount: u128 = u128::from(1000u128) * u128::pow(10, benji_decimals);

    benji_token_client.approve(&system.alice, &vault, &(deposit_amount as i128), &60);
    benji_token_client.approve(&system.bob, &vault, &(deposit_amount as i128), &60);

    let treasury_current_balance: i128 = benji_token_client.balance(&system.treasury);
    println!("Treasury Current Balance => {:?}", treasury_current_balance);
    // ======================================================
    // 5. Deposits (Alice + Bob)
    // ======================================================
    let alice_token_id: u32;
    {
        env.cost_estimate().budget().reset_unlimited();
        alice_token_id = asset_issuer.deposit(&system.alice, &deposit_amount, &None);

        let cpu = env.cost_estimate().budget().cpu_instruction_cost();
        let mem = env.cost_estimate().budget().memory_bytes_cost();
        println!("⛽ CPU used   : {}", cpu);
        println!("🧠 Memory used: {}", mem);
        assert!(cpu < 4_000_000, "deposit gas too high");
        assert!(mem < 1000_000, "deposit memory too high");
    }
    let bob_token_id = asset_issuer.deposit(&system.bob, &deposit_amount, &None);

    assert_eq!(alice_token_id, 1);
    assert_eq!(bob_token_id, 2);

    println!("✅ Deposits completed");
    println!("   Alice NFT ID = {}", alice_token_id);
    println!("   Bob   NFT ID = {}", bob_token_id);

    // ======================================================
    // 6. Simulate 2 months of yield
    // ======================================================
    let distributor_client: YieldDistributorClient = YieldDistributorClient::new(env, &distributor);
    let asset_vault_client: VaultClient = VaultClient::new(env, &vault);

    let vault_current_balance: i128 = benji_token_client.balance(&issuer);
    println!("Vault Current Balance => {:?}", vault_current_balance);
    for month in 1..=2 {
        system.env.ledger().set(LedgerInfo {
            sequence_number: env.ledger().sequence() + (3605 / 5) as u32,
            timestamp: env.ledger().timestamp() + 3605 as u64,
            ..system.env.ledger().get()
        });
        let yield_amount: i128 = (u128::from(10u128) * u128::pow(10, benji_decimals)) as i128; // mock yield per month
        benji_token_client.transfer(&system.admin, &issuer, &yield_amount);
        let vault_current_balance: i128 = benji_token_client.balance(&issuer);
        println!("Vault Current Balance => {:?}", vault_current_balance);

        asset_vault_client.distribute_yield(&system.treasury);

        let vault_current_balance: i128 = benji_token_client.balance(&issuer);
        println!("Vault Current Balance => {:?}", vault_current_balance);

        println!("📈 Month {} yield distributed: {}", month, yield_amount);
    }

    // ======================================================
    // 7. Claim yield
    // ======================================================
    let alice_yield = distributor_client.claim(&system.alice, &(alice_token_id as u64));
    let bob_yield = distributor_client.claim(&system.bob, &(bob_token_id as u64));

    println!("💰 Alice claimed yield = {}", alice_yield);
    println!("💰 Bob   claimed yield = {}", bob_yield);
    assert_eq!(alice_yield, 9997999);
    assert_eq!(bob_yield, 9997999);

    assert!(alice_yield > 0);
    assert!(bob_yield > 0);

    // ======================================================
    // 8. Withdraw
    // ======================================================
    let alice_usst_before = usst.balance(&system.alice);
    let bob_usst_before = usst.balance(&system.bob);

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
    asset_issuer.withdraw(&system.alice, &alice_token_id, &None);

    yld.approve(
        &system.bob,
        &system.core,
        &bob_token_id,
        &(system.env.ledger().sequence() + 5),
    );
    usst.approve(
        &system.bob,
        &system.core,
        &(i128::MAX),
        &(system.env.ledger().sequence() + 5),
    );
    asset_issuer.withdraw(&system.bob, &bob_token_id, &None);

    println!("🏁 Withdraw completed");

    assert!(usst.balance(&system.alice) < alice_usst_before);
    assert!(usst.balance(&system.bob) < bob_usst_before);

    // ======================================================
    // 9. Gas / memory report
    // ======================================================
    let cpu = env.cost_estimate().budget().cpu_instruction_cost();
    let mem = env.cost_estimate().budget().memory_bytes_cost();

    println!("⛽ CPU used   : {}", cpu);
    println!("🧠 Memory used: {}", mem);

    assert!(cpu < 5_000_000);
    assert!(mem < 800_000);

    asset_issuer.withdraw_fees(&system.treasury);
    let treasury_current_balance: i128 = benji_token_client.balance(&system.treasury);
    println!("Treasury Current Balance => {:?}", treasury_current_balance);
    assert_eq!(treasury_current_balance, 60i128);
}
