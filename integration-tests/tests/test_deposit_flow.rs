use asset_issuer::{AssetIssuer, AssetIssuerClient};
use asset_oracle::AssetOracleClient;
use integration_tests::TestIntegratedSystem;
use soroban_sdk::{
    testutils::{Ledger, LedgerInfo},
    vec, Address, Bytes, Env, String, Vec,
};

use stbl_core_interfaces::{
    stbl_token::StblTokenClient, usst_token::UsstTokenClient,
    yield_distributor::YieldDistributorClient, yld_token::YldTokenClient,
};
use stbl_core_types::asset_definition::{AssetStatus, FEES_CONSTANT};

#[test]
fn test_deposit_asset() {
    let system = TestIntegratedSystem::deploy();
    let env = &system.env;

    let register_client = register::StblRegisterClient::new(env, &system.registry);

    let asset_name: String = String::from_str(&env, "BenJi");
    let description: String = String::from_str(&env, "Franklin OnChain U.S. Government Money Fund");
    let benji_decimals: u32 = 18;

    let benji_token = env.register(
        stbl_token::StblToken,
        (
            system.admin.clone(),
            description.clone(),
            asset_name.clone(),
            benji_decimals,
        ),
    );

    let benji_token_client = StblTokenClient::new(env, &benji_token);
    system.grant_minting_access(&benji_token, &system.admin);

    let asset_name: String = String::from_str(&env, "BenJi");
    let description: String = String::from_str(&env, "Franklin OnChain U.S. Government Money Fund");
    // 1️⃣ Add asset
    let asset_id: u64 =
        register_client.add_asset(&system.admin, &asset_name, &description, &1, &2, &true);
    assert_eq!(asset_id, 1);

    // --- Asset contracts ---
    let (rwa_oracle, rwa_oracle_client) =
        system.deploy_usdy_oracle(&benji_token, 1_000_000_000, 9, 2_592_000);
    system.update_usdy_price(&rwa_oracle_client, 1000_000_000 as i128);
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
    oracle_client.setup_asset(&system.admin, &benji_token);

    let issuer = env.register(
        AssetIssuer,
        (system.admin.clone(), system.registry.clone(), asset_id),
    );

    let vault = issuer.clone();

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

    let asset = register_client.fetch_asset_data(&asset_id).unwrap();
    assert_eq!(asset.status, AssetStatus::Enabled);

    let yld_nft_client = YldTokenClient::new(env, &system.yld);
    let usst_token_client = UsstTokenClient::new(env, &system.usst);

    let nft_balance: u32 = yld_nft_client.balance(&system.alice);
    assert_eq!(nft_balance, 0);
    let usst_before_balance: i128 = usst_token_client.balance(&system.alice);
    assert_eq!(usst_before_balance, 0);

    // 3️⃣ Mint Issuer tokens
    system.mint_tokens(&benji_token);
    let deposit_amount: u128 = u128::pow(10, 20);
    benji_token_client.approve(&system.alice, &vault, &(deposit_amount as i128), &60);

    // 4️⃣ Deposit Issuer Token to Mint Usst (core → usst + yld)
    env.cost_estimate().budget().reset_unlimited();
    let token_id = asset_issuer.deposit(&system.alice, &deposit_amount, &None);

    assert_eq!(token_id, 1);

    let cpu = env.cost_estimate().budget().cpu_instruction_cost();
    let mem = env.cost_estimate().budget().memory_bytes_cost();

    println!("CPU instructions used: {}", cpu);
    println!("Memory bytes used: {}", mem);

    assert!(cpu < 3_000_000, "deposit gas too high");
    assert!(mem < 1000_000, "deposit memory too high");

    let is_yld_metadata = yld_nft_client.get_nft_data(&token_id);
    assert_eq!(is_yld_metadata.is_some(), true);
    let yld_metadata = is_yld_metadata.unwrap();
    let fees = yld_metadata.deposit_fee_amount
        + yld_metadata.insurance_fee_amount
        + yld_metadata.haircut_amount;

    assert_eq!(yld_nft_client.balance(&system.alice), nft_balance + 1);
    assert_eq!(
        usst_token_client.balance(&system.alice),
        usst_before_balance + (deposit_amount - fees) as i128
    );
    assert_eq!(benji_token_client.balance(&vault), deposit_amount as i128);
}

#[test]
#[should_panic(expected = "Error(Contract, #101)")]
fn test_deposit_without_approval_fails() {
    let system = TestIntegratedSystem::deploy();
    let env = &system.env;

    let register_client = register::StblRegisterClient::new(env, &system.registry);

    let asset_name: String = String::from_str(&env, "BenJi");
    let description: String = String::from_str(&env, "Franklin OnChain U.S. Government Money Fund");
    let asset_id: u64 = system.deploy_and_setup_asset(asset_name, description);

    let asset = register_client.fetch_asset_data(&asset_id).unwrap();

    let token: Address = asset.token.clone();
    let issuer: Address = asset.issuer.clone();

    // log!(env, "Deployed Token State {:?}", token);

    let issuer_client = AssetIssuerClient::new(env, &issuer);

    // Mint issuer tokens
    system.mint_tokens(&token);

    let deposit_amount: u128 = u128::pow(10, 20);

    // // ❌ No approve() call
    issuer_client.deposit(&system.alice, &deposit_amount, &None);
}

#[test]
#[should_panic(expected = "Error(Contract, #100)")]
fn test_deposit_with_insufficient_balance_fails() {
    let system = TestIntegratedSystem::deploy();
    let env = &system.env;

    let register_client = register::StblRegisterClient::new(env, &system.registry);

    let asset_name: String = String::from_str(&env, "BenJi");
    let description: String = String::from_str(&env, "Franklin OnChain U.S. Government Money Fund");
    let asset_id: u64 = system.deploy_and_setup_asset(asset_name, description);

    let asset = register_client.fetch_asset_data(&asset_id).unwrap();

    let token: Address = asset.token.clone();
    let issuer: Address = asset.issuer.clone();

    // log!(env, "Deployed Token State {:?}", token);

    let issuer_client = AssetIssuerClient::new(env, &issuer);

    // Mint issuer tokens
    system.mint_tokens(&token);
    let token_client = StblTokenClient::new(env, &token);
    let deposit_amount: u128 = u128::pow(10, 22);
    token_client.approve(&system.alice, &issuer, &(deposit_amount as i128), &60);
    // // ❌ InsufficientBalance call
    issuer_client.deposit(&system.alice, &deposit_amount, &None);
}

#[test]
#[should_panic(expected = "Error(Contract, #211)]")]
fn test_deposit_with_limit_exceeds_fails() {
    let system = TestIntegratedSystem::deploy();
    let env = &system.env;

    let register_client = register::StblRegisterClient::new(env, &system.registry);

    let asset_name: String = String::from_str(&env, "BenJi");
    let description: String = String::from_str(&env, "Franklin OnChain U.S. Government Money Fund");
    let asset_id: u64 = system.deploy_and_setup_asset(asset_name, description);

    register_client.set_limits(&system.admin, &asset_id, &10, &0);

    let asset = register_client.fetch_asset_data(&asset_id).unwrap();

    let token: Address = asset.token.clone();
    let issuer: Address = asset.issuer.clone();

    // log!(env, "Deployed Token State {:?}", token);

    let issuer_client = AssetIssuerClient::new(env, &issuer);

    // Mint issuer tokens
    system.mint_tokens(&token);
    let token_client = StblTokenClient::new(env, &token);
    let deposit_amount: u128 = u128::pow(10, 20);
    token_client.approve(&system.alice, &issuer, &(deposit_amount as i128), &60);
    // // ❌ InsufficientBalance call
    issuer_client.deposit(&system.alice, &deposit_amount, &None);
}

#[test]
#[should_panic(expected = "Error(Contract, #407)]")]
fn test_deposit_with_slippage_exceeded() {
    let system = TestIntegratedSystem::deploy();
    let env = &system.env;

    let register_client = register::StblRegisterClient::new(env, &system.registry);

    let asset_name: String = String::from_str(&env, "BenJi");
    let description: String = String::from_str(&env, "Franklin OnChain U.S. Government Money Fund");
    let asset_id: u64 = system.deploy_and_setup_asset(asset_name, description);

    register_client.set_limits(&system.admin, &asset_id, &10, &0);

    let asset = register_client.fetch_asset_data(&asset_id).unwrap();

    let token: Address = asset.token.clone();
    let issuer: Address = asset.issuer.clone();

    // log!(env, "Deployed Token State {:?}", token);

    let issuer_client = AssetIssuerClient::new(env, &issuer);

    // Mint issuer tokens
    system.mint_tokens(&token);
    let token_client = StblTokenClient::new(env, &token);
    let deposit_amount: u128 = u128::pow(10, 20);
    token_client.approve(&system.alice, &issuer, &(deposit_amount as i128), &60);
    // // ❌ InsufficientBalance call
    issuer_client.deposit(&system.alice, &deposit_amount, &Some(deposit_amount));
}

#[test]
#[should_panic(expected = "Error(Contract, #406)]")]
fn test_deposit_with_min_amount() {
    let system = TestIntegratedSystem::deploy();
    let env = &system.env;

    let register_client = register::StblRegisterClient::new(env, &system.registry);

    let asset_name: String = String::from_str(&env, "BenJi");
    let description: String = String::from_str(&env, "Franklin OnChain U.S. Government Money Fund");
    let asset_id: u64 = system.deploy_and_setup_asset(asset_name, description);
    let asset = register_client.fetch_asset_data(&asset_id).unwrap();

    register_client.set_limits(&system.admin, &asset_id, &asset.limit, &0);

    let issuer: Address = asset.issuer.clone();

    let issuer_client = AssetIssuerClient::new(env, &issuer);

    let deposit_amount: u128 = 0;
    let response = issuer_client.try_deposit(&system.alice, &deposit_amount, &Some(deposit_amount));
    assert_eq!(response.is_err(), true);
    let min_deposit_amount: u128 = 1000_000;
    register_client.set_limits(&system.admin, &asset_id, &asset.limit, &min_deposit_amount);

    let response = issuer_client.try_deposit(&system.alice, &0, &Some(deposit_amount));
    assert_eq!(response.is_err(), true);
    issuer_client.deposit(&system.alice, &deposit_amount, &Some(deposit_amount));
}

#[test]
fn test_asset_decimal_normalization() {
    let system = TestIntegratedSystem::deploy();
    let env = &system.env;

    let register_client = register::StblRegisterClient::new(env, &system.registry);

    let benji_decimals: u32 = 6;
    let usst_decimals: u32 = 18;
    let benji_token = env.register(
        usst_token::UsstToken,
        (system.admin.clone(), Some(benji_decimals)),
    );
    let benji_token_client = StblTokenClient::new(env, &benji_token);
    system.grant_minting_access(&benji_token, &system.admin);

    let asset_name: String = String::from_str(&env, "BenJi");
    let description: String = String::from_str(&env, "Franklin OnChain U.S. Government Money Fund");
    // 1️⃣ Add asset
    let asset_id: u64 =
        register_client.add_asset(&system.admin, &asset_name, &description, &1, &2, &true);
    assert_eq!(asset_id, 1);

    // --- Asset contracts ---
    let (rwa_oracle, rwa_oracle_client) =
        system.deploy_usdy_oracle(&benji_token, 1_000_000_000, 9, 2_592_000);
    system.update_usdy_price(&rwa_oracle_client, 1000_000_000 as i128);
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
    oracle_client.setup_asset(&system.admin, &benji_token);

    let issuer = env.register(
        AssetIssuer,
        (system.admin.clone(), system.registry.clone(), asset_id),
    );

    let vault = issuer.clone();

    let distributor = env.register(
        asset_yield_distributor::AssetYieldDistributor,
        (system.admin.clone(), system.registry.clone(), asset_id),
    );

    let fees: Vec<u128> = vec![env, 10_000_000, 20_000_000, 30_000_000, 40_000_000];
    // // 2️⃣ Setup asset
    register_client.setup_asset(
        &system.admin,
        &asset_id,
        &vec![
            &env,
            benji_token.clone(),
            issuer.clone(),
            distributor.clone(),
            oracle.clone(),
        ],
        &50_000_000,
        &u128::pow(10, 24),
        &fees,
        &7200,
        &3600,
        &Bytes::new(env),
    );

    system.env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + 1 as u32,
        timestamp: env.ledger().timestamp() + 5,
        ..system.env.ledger().get()
    });
    let price: u128 = 1000_000_000;
    system.update_usdy_price(&rwa_oracle_client, price as i128);
    let asset_issuer = AssetIssuerClient::new(env, &issuer);

    let asset = register_client.fetch_asset_data(&asset_id).unwrap();
    assert_eq!(asset.status, AssetStatus::Enabled);

    let yld_nft_client = YldTokenClient::new(env, &system.yld);
    let usst_token_client = UsstTokenClient::new(env, &system.usst);
    assert_eq!(usst_decimals, usst_token_client.decimals());
    let nft_balance: u32 = yld_nft_client.balance(&system.alice);
    assert_eq!(nft_balance, 0);
    let usst_before_balance: i128 = usst_token_client.balance(&system.alice);
    assert_eq!(usst_before_balance, 0);

    // 3️⃣ Mint Issuer tokens
    system.mint_tokens(&benji_token);
    let deposit_amount: u128 = u128::from(1000u128) * u128::pow(10, benji_decimals);
    let deposit_converted_amount: u128 =
        deposit_amount * u128::pow(10, usst_decimals) / u128::pow(10, benji_decimals);
    benji_token_client.approve(
        &system.alice,
        &vault,
        &(deposit_amount as i128),
        &env.ledger().sequence(),
    );

    let token_id = asset_issuer.deposit(&system.alice, &deposit_amount, &None);

    assert_eq!(token_id, 1);

    let is_yld_metadata = yld_nft_client.get_nft_data(&token_id);
    assert_eq!(is_yld_metadata.is_some(), true);
    let yld_metadata = is_yld_metadata.unwrap();
    let total_fees = yld_metadata.deposit_fee_amount
        + yld_metadata.insurance_fee_amount
        + yld_metadata.haircut_amount;

    assert_eq!(
        yld_metadata.deposit_fee_amount,
        deposit_converted_amount * asset.deposit_fees / FEES_CONSTANT
    );
    assert_eq!(
        yld_metadata.insurance_fee_amount,
        deposit_converted_amount * asset.insurance_fees / FEES_CONSTANT
    );
    assert_eq!(
        yld_metadata.haircut_amount,
        deposit_converted_amount * asset.cut / FEES_CONSTANT
    );
    assert_eq!(
        yld_metadata.withdraw_fee_amount,
        deposit_converted_amount * asset.withdraw_fees / FEES_CONSTANT
    );

    assert_eq!(yld_nft_client.balance(&system.alice), nft_balance + 1);
    assert_eq!(
        usst_token_client.balance(&system.alice),
        usst_before_balance + (deposit_converted_amount - total_fees) as i128
    );
    assert_eq!(benji_token_client.balance(&vault), deposit_amount as i128);

    let yield_distributor_client = YieldDistributorClient::new(env, &distributor);
    let staked_position = yield_distributor_client.fetch_staking_data(&(token_id as u64));

    println!(
        "balance {:?}, earned {:?}, is_active {:?}",
        staked_position.balance, staked_position.earned, staked_position.is_active
    );

    println!(
        "4, Current Ledger Info {:?}, {:?}",
        system.env.ledger().sequence(),
        system.env.ledger().timestamp()
    );
    system.env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + 1000 as u32,
        timestamp: env.ledger().timestamp() + 5000,
        ..system.env.ledger().get()
    });

    system.update_usdy_price(&rwa_oracle_client, price as i128);
    yld_nft_client.approve(
        &system.alice,
        &system.core,
        &token_id,
        &(system.env.ledger().sequence() + 5),
    );
    usst_token_client.approve(
        &system.alice,
        &system.core,
        &(yld_metadata.stable_value_net as i128),
        &(system.env.ledger().sequence() + 5),
    );
    asset_issuer.withdraw(&system.alice, &token_id, &None);
}

#[test]
fn test_fuzz_deposit_calls() {
    let system = TestIntegratedSystem::deploy();
    let env = &system.env;

    let register_client = register::StblRegisterClient::new(env, &system.registry);

    let benji_decimals: u32 = 18;
    let usst_decimals: u32 = 18;
    let benji_token = env.register(
        usst_token::UsstToken,
        (system.admin.clone(), Some(benji_decimals)),
    );
    let benji_token_client = UsstTokenClient::new(env, &benji_token);
    system.grant_minting_access(&benji_token, &system.admin);

    let asset_name: String = String::from_str(&env, "BenJi");
    let description: String = String::from_str(&env, "Franklin OnChain U.S. Government Money Fund");
    // 1️⃣ Add asset
    let asset_id: u64 =
        register_client.add_asset(&system.admin, &asset_name, &description, &1, &2, &true);
    assert_eq!(asset_id, 1);

    // --- Asset contracts ---
    let (rwa_oracle, rwa_oracle_client) =
        system.deploy_usdy_oracle(&benji_token, 1_000_000_000, 9, 2_592_000);
    system.update_usdy_price(&rwa_oracle_client, 1000_000_000 as i128);
    let init_price_decimal: u32 = 9;
    let init_price_threshold: u64 = 11000;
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
    oracle_client.setup_asset(&system.admin, &benji_token);

    let issuer = env.register(
        AssetIssuer,
        (system.admin.clone(), system.registry.clone(), asset_id),
    );

    let distributor = env.register(
        asset_yield_distributor::AssetYieldDistributor,
        (system.admin.clone(), system.registry.clone(), asset_id),
    );

    let fees: Vec<u128> = vec![env, 10_000_000, 20_000_000, 30_000_000, 40_000_000];
    // // 2️⃣ Setup asset
    register_client.setup_asset(
        &system.admin,
        &asset_id,
        &vec![
            &env,
            benji_token.clone(),
            issuer.clone(),
            distributor.clone(),
            oracle.clone(),
        ],
        &50_000_000,
        &u128::pow(10, 30),
        &fees,
        &7200,
        &3600,
        &Bytes::new(env),
    );

    system.env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + 1 as u32,
        timestamp: env.ledger().timestamp() + 5,
        ..system.env.ledger().get()
    });
    let price: u128 = 1000_000_000;
    system.update_usdy_price(&rwa_oracle_client, price as i128);
    let asset_issuer = AssetIssuerClient::new(env, &issuer);

    let asset = register_client.fetch_asset_data(&asset_id).unwrap();
    assert_eq!(asset.status, AssetStatus::Enabled);

    let yld_nft_client = YldTokenClient::new(env, &system.yld);
    let usst_token_client = UsstTokenClient::new(env, &system.usst);
    assert_eq!(usst_decimals, usst_token_client.decimals());
    let nft_balance: u32 = yld_nft_client.balance(&system.alice);
    assert_eq!(nft_balance, 0);
    let usst_before_balance: i128 = usst_token_client.balance(&system.alice);
    assert_eq!(usst_before_balance, 0);

    // 3️⃣ Mint Issuer tokens
    let amount: u128 = u128::pow(10, 28) / 2 - 1;
    benji_token_client.mint(&system.admin, &system.alice, &amount);
    benji_token_client.mint(&system.admin, &system.bob, &amount);
    benji_token_client.approve(
        &system.alice,
        &issuer,
        &(u128::pow(10, 28) as i128),
        &env.ledger().max_live_until_ledger(),
    );
    benji_token_client.approve(
        &system.bob,
        &issuer,
        &(u128::pow(10, 28) as i128),
        &env.ledger().max_live_until_ledger(),
    );

    let mut alice_deposited_amount: u128 = 0;
    let mut alice_deposit_count: u32 = 0;
    let mut bob_deposited_amount: u128 = 0;
    let mut bob_deposit_count: u32 = 0;

    for index in 0..5 {
        println!("Running Iteration {:?}", index);
        system.env.ledger().set(LedgerInfo {
            sequence_number: env.ledger().sequence() + 1 as u32,
            timestamp: env.ledger().timestamp() + 5,
            ..system.env.ledger().get()
        });
        let deposit_amount = rand_in_range(env, u128::pow(10, 18), u128::pow(10, 25));
        env.cost_estimate().budget().reset_unlimited();
        if deposit_amount % 2 == 0 {
            println!("Alice Depositing Amount {:?}", deposit_amount);
            alice_deposit_count += 1;
            alice_deposited_amount += deposit_amount;
            let _ = asset_issuer.deposit(&system.alice, &deposit_amount, &None);
        } else {
            println!("Bob Depositing Amount {:?}", deposit_amount);
            bob_deposit_count += 1;
            bob_deposited_amount += deposit_amount;
            let _ = asset_issuer.deposit(&system.bob, &deposit_amount, &None);
        }
        let cpu = env.cost_estimate().budget().cpu_instruction_cost();
        let mem = env.cost_estimate().budget().memory_bytes_cost();

        println!("⛽ CPU used   : {}", cpu);
        println!("🧠 Memory used: {}", mem);
    }

    assert_eq!(
        benji_token_client.balance(&system.alice) as u128,
        amount - alice_deposited_amount
    );
    assert_eq!(
        benji_token_client.balance(&system.bob) as u128,
        amount - bob_deposited_amount
    );
    assert_eq!(yld_nft_client.balance(&system.alice), alice_deposit_count);
    assert_eq!(yld_nft_client.balance(&system.bob), bob_deposit_count);
}

#[test]
fn test_fuzz_deposit_calls_on_new_issuer() {
    let system = TestIntegratedSystem::deploy();
    let env = &system.env;

    let register_client = register::StblRegisterClient::new(env, &system.registry);

    let benji_decimals: u32 = 18;
    let usst_decimals: u32 = 18;
    let benji_token = env.register(
        usst_token::UsstToken,
        (system.admin.clone(), Some(benji_decimals)),
    );
    let benji_token_client = UsstTokenClient::new(env, &benji_token);
    system.grant_minting_access(&benji_token, &system.admin);

    let asset_name: String = String::from_str(&env, "BenJi");
    let description: String = String::from_str(&env, "Franklin OnChain U.S. Government Money Fund");
    // 1️⃣ Add asset
    let asset_id: u64 =
        register_client.add_asset(&system.admin, &asset_name, &description, &1, &2, &true);
    assert_eq!(asset_id, 1);

    // --- Asset contracts ---
    let (rwa_oracle, rwa_oracle_client) =
        system.deploy_usdy_oracle(&benji_token, 1_000_000_000, 9, 2_592_000);
    system.update_usdy_price(&rwa_oracle_client, 1000_000_000 as i128);
    let init_price_decimal: u32 = 9;
    let init_price_threshold: u64 = 11000;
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
    oracle_client.setup_asset(&system.admin, &benji_token);

    let issuer = env.register(
        AssetIssuer,
        (system.admin.clone(), system.registry.clone(), asset_id),
    );

    let distributor = env.register(
        asset_yield_distributor::AssetYieldDistributor,
        (system.admin.clone(), system.registry.clone(), asset_id),
    );

    let fees: Vec<u128> = vec![env, 10_000_000, 20_000_000, 30_000_000, 40_000_000];
    // // 2️⃣ Setup asset
    register_client.setup_asset(
        &system.admin,
        &asset_id,
        &vec![
            &env,
            benji_token.clone(),
            issuer.clone(),
            distributor.clone(),
            oracle.clone(),
        ],
        &50_000_000,
        &u128::pow(10, 30),
        &fees,
        &7200,
        &3600,
        &Bytes::new(env),
    );

    system.env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + 1 as u32,
        timestamp: env.ledger().timestamp() + 5,
        ..system.env.ledger().get()
    });
    let price: u128 = 1000_000_000;
    system.update_usdy_price(&rwa_oracle_client, price as i128);
    let asset_issuer = AssetIssuerClient::new(env, &issuer);

    let asset = register_client.fetch_asset_data(&asset_id).unwrap();
    assert_eq!(asset.status, AssetStatus::Enabled);

    let yld_nft_client = YldTokenClient::new(env, &system.yld);
    let usst_token_client = UsstTokenClient::new(env, &system.usst);
    assert_eq!(usst_decimals, usst_token_client.decimals());
    let nft_balance: u32 = yld_nft_client.balance(&system.alice);
    assert_eq!(nft_balance, 0);
    let usst_before_balance: i128 = usst_token_client.balance(&system.alice);
    assert_eq!(usst_before_balance, 0);

    // 3️⃣ Mint Issuer tokens
    let amount: u128 = u128::pow(10, 28) / 2 - 1;
    benji_token_client.mint(&system.admin, &system.alice, &amount);
    benji_token_client.mint(&system.admin, &system.bob, &amount);
    benji_token_client.approve(
        &system.alice,
        &issuer,
        &(u128::pow(10, 28) as i128),
        &env.ledger().max_live_until_ledger(),
    );
    benji_token_client.approve(
        &system.bob,
        &issuer,
        &(u128::pow(10, 28) as i128),
        &env.ledger().max_live_until_ledger(),
    );

    let mut alice_deposited_amount: u128 = 0;
    let mut alice_deposit_count: u32 = 0;
    let mut bob_deposited_amount: u128 = 0;
    let mut bob_deposit_count: u32 = 0;

    for index in 0..5 {
        println!("Running Iteration {:?}", index);
        system.env.ledger().set(LedgerInfo {
            sequence_number: env.ledger().sequence() + 1 as u32,
            timestamp: env.ledger().timestamp() + 5,
            ..system.env.ledger().get()
        });
        let deposit_amount = rand_in_range(env, u128::pow(10, 18), u128::pow(10, 25));
        env.cost_estimate().budget().reset_unlimited();
        if deposit_amount % 2 == 0 {
            println!("Alice Depositing Amount {:?}", deposit_amount);
            alice_deposit_count += 1;
            alice_deposited_amount += deposit_amount;
            let _ = asset_issuer.deposit(&system.alice, &deposit_amount, &None);
        } else {
            println!("Bob Depositing Amount {:?}", deposit_amount);
            bob_deposit_count += 1;
            bob_deposited_amount += deposit_amount;
            let _ = asset_issuer.deposit(&system.bob, &deposit_amount, &None);
        }
        let cpu = env.cost_estimate().budget().cpu_instruction_cost();
        let mem = env.cost_estimate().budget().memory_bytes_cost();

        println!("⛽ CPU used   : {}", cpu);
        println!("🧠 Memory used: {}", mem);
    }

    assert_eq!(
        benji_token_client.balance(&system.alice) as u128,
        amount - alice_deposited_amount
    );
    assert_eq!(
        benji_token_client.balance(&system.bob) as u128,
        amount - bob_deposited_amount
    );
    assert_eq!(yld_nft_client.balance(&system.alice), alice_deposit_count);
    assert_eq!(yld_nft_client.balance(&system.bob), bob_deposit_count);
}

fn rand_in_range(env: &Env, min: u128, max: u128) -> u128 {
    assert!(min < max);

    let mut seed = env.ledger().sequence() as u128 + env.ledger().timestamp() as u128;
    seed = seed % 100;

    let range = (max - min) as u128;
    (min as u128 + ((seed * range) / 100)) as u128
}
