use asset_issuer::AssetIssuerClient;
use integration_tests::TestIntegratedSystem;
use soroban_sdk::testutils::{Ledger, LedgerInfo};
use soroban_sdk::{vec, Bytes, String, Vec};
use stbl_core_interfaces::{
    oracle::{AssetOracleClient, ExternalOracleClient},
    stbl_token::StblTokenClient,
    usst_token::UsstTokenClient,
    yld_token::YldTokenClient,
};
use stbl_core_types::asset_definition::AssetStatus;

const MINUTE: u64 = 60;
const HOUR: u64 = MINUTE * 60;
const DAY: u64 = HOUR * 24;

#[test]
fn test_withdraw_pt_asset() {
    let system = TestIntegratedSystem::deploy();
    let env = &system.env;

    let register_client = register::StblRegisterClient::new(env, &system.registry);

    let benji_token = env.register(stbl_token::StblToken, (system.admin.clone(),));
    let benji_token_client = StblTokenClient::new(env, &benji_token);
    system.grant_minting_access(&benji_token, &system.admin);

    let asset_name: String = String::from_str(&env, "BenJi");
    let description: String = String::from_str(&env, "Franklin OnChain U.S. Government Money Fund");
    // 1️⃣ Add asset
    let asset_id: u64 =
        register_client.add_asset(&system.admin, &asset_name, &description, &1, &2, &true);
    assert_eq!(asset_id, 1);

    // --- Asset contracts ---
    let rwa_oracle = env.register(rwa_oracle::RwaOracle, (system.admin.clone(),));
    let rwa_oracle_client = ExternalOracleClient::new(env, &rwa_oracle);
    let price: u128 = 1000_000_000;
    rwa_oracle_client.set_price_data(&price, &env.ledger().timestamp());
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

    let issuer = env.register(
        asset_issuer::AssetIssuer,
        (system.admin.clone(), system.registry.clone(), asset_id),
    );

    let vault = env.register(
        asset_vault::AssetVault,
        (system.admin.clone(), system.registry.clone(), asset_id),
    );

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
            vault.clone(),
            oracle.clone(),
        ],
        &10,
        &u128::pow(10, 24),
        &fees,
        &(DAY * 3),
        &DAY,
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

    println!(
        "1, Current Ledger Info {:?}, {:?}",
        system.env.ledger().sequence(),
        system.env.ledger().timestamp()
    );
    system.env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + 2,
        timestamp: env.ledger().timestamp() + 10,
        ..system.env.ledger().get()
    });
    let deposit_amount: u128 = u128::pow(10, 20);
    benji_token_client.approve(
        &system.alice,
        &vault,
        &(deposit_amount as i128),
        &(env.ledger().sequence() + 60),
    );
    // 4️⃣ Deposit Issuer Token to Mint Usst (core → usst + yld)
    env.cost_estimate().budget().reset_unlimited();
    let first_deposit_id = asset_issuer.deposit(&system.alice, &deposit_amount, &None);

    assert_eq!(first_deposit_id, 1);

    let cpu = env.cost_estimate().budget().cpu_instruction_cost();
    let mem = env.cost_estimate().budget().memory_bytes_cost();

    println!("CPU instructions used: {}", cpu);
    println!("Memory bytes used: {}", mem);

    assert!(cpu < 3_000_000, "deposit gas too high");
    assert!(mem < 500_000, "deposit memory too high");

    // Second Deposit
    println!(
        "2, Current Ledger Info {:?}, {:?}",
        system.env.ledger().sequence(),
        system.env.ledger().timestamp()
    );
    system.env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + (DAY / 5) as u32,
        timestamp: env.ledger().timestamp() + DAY,
        ..system.env.ledger().get()
    });
    let deposit_amount: u128 = u128::pow(10, 20);
    rwa_oracle_client.set_price_data(&price, &env.ledger().timestamp());
    benji_token_client.approve(
        &system.alice,
        &vault,
        &(deposit_amount as i128),
        &(env.ledger().sequence() + 60),
    );
    env.cost_estimate().budget().reset_unlimited();
    let second_deposit_id = asset_issuer.deposit(&system.alice, &deposit_amount, &None);

    assert_eq!(second_deposit_id, 2);

    let cpu = env.cost_estimate().budget().cpu_instruction_cost();
    let mem = env.cost_estimate().budget().memory_bytes_cost();

    println!("CPU instructions used: {}", cpu);
    println!("Memory bytes used: {}", mem);

    assert!(cpu < 3_000_000, "deposit gas too high");
    assert!(mem < 600_000, "deposit memory too high");

    // Third Deposit
    println!(
        "3, Current Ledger Info {:?}, {:?}",
        system.env.ledger().sequence(),
        system.env.ledger().timestamp()
    );
    system.env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + (DAY / 5) as u32,
        timestamp: env.ledger().timestamp() + DAY,
        ..system.env.ledger().get()
    });
    let deposit_amount: u128 = u128::pow(10, 20);
    rwa_oracle_client.set_price_data(&price, &env.ledger().timestamp());
    benji_token_client.approve(
        &system.alice,
        &vault,
        &(deposit_amount as i128),
        &(env.ledger().sequence() + 60),
    );
    // 4️⃣ Deposit Issuer Token to Mint Usst (core → usst + yld)
    env.cost_estimate().budget().reset_unlimited();
    let third_deposit_id = asset_issuer.deposit(&system.alice, &deposit_amount, &None);

    assert_eq!(third_deposit_id, 3);

    let cpu = env.cost_estimate().budget().cpu_instruction_cost();
    let mem = env.cost_estimate().budget().memory_bytes_cost();

    println!("CPU instructions used: {}", cpu);
    println!("Memory bytes used: {}", mem);

    assert!(cpu < 3_000_000, "deposit gas too high");
    assert!(mem < 600_000, "deposit memory too high");

    let is_yld_metadata = yld_nft_client.get_nft_data(&first_deposit_id);
    assert_eq!(is_yld_metadata.is_some(), true);
    let yld_metadata = is_yld_metadata.unwrap();
    let fees = yld_metadata.deposit_fee_amount
        + yld_metadata.insurance_fee_amount
        + yld_metadata.haircut_amount;

    assert_eq!(yld_nft_client.balance(&system.alice), nft_balance + 3);
    assert_eq!(
        usst_token_client.balance(&system.alice),
        usst_before_balance + 3 * (deposit_amount - fees) as i128
    );
    assert_eq!(
        benji_token_client.balance(&vault),
        3 * deposit_amount as i128
    );

    println!(
        "4, Current Ledger Info {:?}, {:?}",
        system.env.ledger().sequence(),
        system.env.ledger().timestamp()
    );
    system.env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + (DAY / 5) as u32,
        timestamp: env.ledger().timestamp() + DAY,
        ..system.env.ledger().get()
    });

    {
        let deposit_metadata = yld_nft_client.get_nft_data(&first_deposit_id).unwrap();
        let epoch_from_deposit = env.ledger().timestamp() - deposit_metadata.deposit_timestamp;
        println!(
            " => epoch_from_first_deposit {:?}",
            epoch_from_deposit as f64 / DAY as f64
        );

        let deposit_metadata = yld_nft_client.get_nft_data(&second_deposit_id).unwrap();
        let epoch_from_deposit = env.ledger().timestamp() - deposit_metadata.deposit_timestamp;
        println!(
            " => epoch_from_second_deposit {:?}",
            epoch_from_deposit as f64 / DAY as f64
        );

        let deposit_metadata = yld_nft_client.get_nft_data(&third_deposit_id).unwrap();
        let epoch_from_deposit = env.ledger().timestamp() - deposit_metadata.deposit_timestamp;
        println!(
            " => epoch_from_third_deposit {:?}",
            epoch_from_deposit as f64 / DAY as f64
        );
    }

    rwa_oracle_client.set_price_data(&price, &env.ledger().timestamp());
    yld_nft_client.approve(
        &system.alice,
        &system.core,
        &first_deposit_id,
        &(system.env.ledger().sequence() + 5),
    );
    usst_token_client.approve(
        &system.alice,
        &system.core,
        &(deposit_amount as i128),
        &(system.env.ledger().sequence() + 5),
    );
    asset_issuer.withdraw(&system.alice, &first_deposit_id, &None);

    println!(
        "5, Current Ledger Info {:?}, {:?}",
        system.env.ledger().sequence(),
        system.env.ledger().timestamp()
    );
    system.env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + (DAY / 5) as u32,
        timestamp: env.ledger().timestamp() + DAY,
        ..system.env.ledger().get()
    });

    {
        let deposit_metadata = yld_nft_client.get_nft_data(&first_deposit_id).unwrap();
        let epoch_from_deposit = env.ledger().timestamp() - deposit_metadata.deposit_timestamp;
        println!(
            " => epoch_from_first_deposit {:?}",
            epoch_from_deposit as f64 / DAY as f64
        );

        let deposit_metadata = yld_nft_client.get_nft_data(&second_deposit_id).unwrap();
        let epoch_from_deposit = env.ledger().timestamp() - deposit_metadata.deposit_timestamp;
        println!(
            " => epoch_from_second_deposit {:?}",
            epoch_from_deposit as f64 / DAY as f64
        );

        let deposit_metadata = yld_nft_client.get_nft_data(&third_deposit_id).unwrap();
        let epoch_from_deposit = env.ledger().timestamp() - deposit_metadata.deposit_timestamp;
        println!(
            " => epoch_from_third_deposit {:?}",
            epoch_from_deposit as f64 / DAY as f64
        );
    }

    rwa_oracle_client.set_price_data(&price, &env.ledger().timestamp());
    yld_nft_client.approve(
        &system.alice,
        &system.core,
        &second_deposit_id,
        &(system.env.ledger().sequence() + 5),
    );
    usst_token_client.approve(
        &system.alice,
        &system.core,
        &(deposit_amount as i128),
        &(system.env.ledger().sequence() + 5),
    );
    asset_issuer.withdraw(&system.alice, &second_deposit_id, &None);

    rwa_oracle_client.set_price_data(&price, &env.ledger().timestamp());
    yld_nft_client.approve(
        &system.alice,
        &system.core,
        &third_deposit_id,
        &(system.env.ledger().sequence() + 5),
    );
    usst_token_client.approve(
        &system.alice,
        &system.core,
        &(deposit_amount as i128),
        &(system.env.ledger().sequence() + 5),
    );

    asset_issuer.withdraw(&system.alice, &third_deposit_id, &None);
}

#[test]
#[should_panic(expected = "STBL_Asset_WithdrawDurationNotReached")]
fn test_withdraw_lt_asset() {
    let system = TestIntegratedSystem::deploy();
    let env = &system.env;

    let register_client = register::StblRegisterClient::new(env, &system.registry);

    let benji_token = env.register(stbl_token::StblToken, (system.admin.clone(),));
    let benji_token_client = StblTokenClient::new(env, &benji_token);
    system.grant_minting_access(&benji_token, &system.admin);

    let asset_name: String = String::from_str(&env, "BenJi");
    let description: String = String::from_str(&env, "Franklin OnChain U.S. Government Money Fund");
    // 1️⃣ Add asset
    let asset_id: u64 =
        register_client.add_asset(&system.admin, &asset_name, &description, &1, &1, &true);
    assert_eq!(asset_id, 1);

    // --- Asset contracts ---
    let rwa_oracle = env.register(rwa_oracle::RwaOracle, (system.admin.clone(),));
    let rwa_oracle_client = ExternalOracleClient::new(env, &rwa_oracle);
    let price: u128 = 1000_000_000;
    rwa_oracle_client.set_price_data(&price, &env.ledger().timestamp());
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

    let issuer = env.register(
        asset_issuer::AssetIssuer,
        (system.admin.clone(), system.registry.clone(), asset_id),
    );

    let vault = env.register(
        asset_vault::AssetVault,
        (system.admin.clone(), system.registry.clone(), asset_id),
    );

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
            vault.clone(),
            oracle.clone(),
        ],
        &10,
        &u128::pow(10, 24),
        &fees,
        &(DAY * 3),
        &DAY,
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

    println!(
        "1, Current Ledger Info {:?}, {:?}",
        system.env.ledger().sequence(),
        system.env.ledger().timestamp()
    );
    system.env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + 2,
        timestamp: env.ledger().timestamp() + 10,
        ..system.env.ledger().get()
    });
    let deposit_amount: u128 = u128::pow(10, 20);
    benji_token_client.approve(
        &system.alice,
        &vault,
        &(deposit_amount as i128),
        &(env.ledger().sequence() + 60),
    );
    // 4️⃣ Deposit Issuer Token to Mint Usst (core → usst + yld)
    env.cost_estimate().budget().reset_unlimited();
    let first_deposit_id = asset_issuer.deposit(&system.alice, &deposit_amount, &None);

    assert_eq!(first_deposit_id, 1);

    let cpu = env.cost_estimate().budget().cpu_instruction_cost();
    let mem = env.cost_estimate().budget().memory_bytes_cost();

    println!("CPU instructions used: {}", cpu);
    println!("Memory bytes used: {}", mem);

    assert!(cpu < 3_000_000, "deposit gas too high");
    assert!(mem < 500_000, "deposit memory too high");

    // Second Deposit
    println!(
        "2, Current Ledger Info {:?}, {:?}",
        system.env.ledger().sequence(),
        system.env.ledger().timestamp()
    );
    system.env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + (DAY / 5) as u32,
        timestamp: env.ledger().timestamp() + DAY,
        ..system.env.ledger().get()
    });
    let deposit_amount: u128 = u128::pow(10, 20);
    rwa_oracle_client.set_price_data(&price, &env.ledger().timestamp());
    benji_token_client.approve(
        &system.alice,
        &vault,
        &(deposit_amount as i128),
        &(env.ledger().sequence() + 60),
    );
    env.cost_estimate().budget().reset_unlimited();
    let second_deposit_id = asset_issuer.deposit(&system.alice, &deposit_amount, &None);

    assert_eq!(second_deposit_id, 2);

    let cpu = env.cost_estimate().budget().cpu_instruction_cost();
    let mem = env.cost_estimate().budget().memory_bytes_cost();

    println!("CPU instructions used: {}", cpu);
    println!("Memory bytes used: {}", mem);

    assert!(cpu < 3_000_000, "deposit gas too high");
    assert!(mem < 600_000, "deposit memory too high");

    // Third Deposit
    println!(
        "3, Current Ledger Info {:?}, {:?}",
        system.env.ledger().sequence(),
        system.env.ledger().timestamp()
    );
    system.env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + (DAY / 5) as u32,
        timestamp: env.ledger().timestamp() + DAY,
        ..system.env.ledger().get()
    });
    let deposit_amount: u128 = u128::pow(10, 20);
    rwa_oracle_client.set_price_data(&price, &env.ledger().timestamp());
    benji_token_client.approve(
        &system.alice,
        &vault,
        &(deposit_amount as i128),
        &(env.ledger().sequence() + 60),
    );
    // 4️⃣ Deposit Issuer Token to Mint Usst (core → usst + yld)
    env.cost_estimate().budget().reset_unlimited();
    let third_deposit_id = asset_issuer.deposit(&system.alice, &deposit_amount, &None);

    assert_eq!(third_deposit_id, 3);

    let cpu = env.cost_estimate().budget().cpu_instruction_cost();
    let mem = env.cost_estimate().budget().memory_bytes_cost();

    println!("CPU instructions used: {}", cpu);
    println!("Memory bytes used: {}", mem);

    assert!(cpu < 3_000_000, "deposit gas too high");
    assert!(mem < 600_000, "deposit memory too high");

    let is_yld_metadata = yld_nft_client.get_nft_data(&first_deposit_id);
    assert_eq!(is_yld_metadata.is_some(), true);
    let yld_metadata = is_yld_metadata.unwrap();
    let fees = yld_metadata.deposit_fee_amount
        + yld_metadata.insurance_fee_amount
        + yld_metadata.haircut_amount;

    assert_eq!(yld_nft_client.balance(&system.alice), nft_balance + 3);
    assert_eq!(
        usst_token_client.balance(&system.alice),
        usst_before_balance + 3 * (deposit_amount - fees) as i128
    );
    assert_eq!(
        benji_token_client.balance(&vault),
        3 * deposit_amount as i128
    );

    println!(
        "4, Current Ledger Info {:?}, {:?}",
        system.env.ledger().sequence(),
        system.env.ledger().timestamp()
    );
    system.env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + (DAY / 5) as u32,
        timestamp: env.ledger().timestamp() + DAY,
        ..system.env.ledger().get()
    });

    {
        let deposit_metadata = yld_nft_client.get_nft_data(&first_deposit_id).unwrap();
        let epoch_from_deposit = env.ledger().timestamp() - deposit_metadata.deposit_timestamp;
        println!(
            " => epoch_from_first_deposit {:?}",
            epoch_from_deposit as f64 / DAY as f64
        );

        let deposit_metadata = yld_nft_client.get_nft_data(&second_deposit_id).unwrap();
        let epoch_from_deposit = env.ledger().timestamp() - deposit_metadata.deposit_timestamp;
        println!(
            " => epoch_from_second_deposit {:?}",
            epoch_from_deposit as f64 / DAY as f64
        );

        let deposit_metadata = yld_nft_client.get_nft_data(&third_deposit_id).unwrap();
        let epoch_from_deposit = env.ledger().timestamp() - deposit_metadata.deposit_timestamp;
        println!(
            " => epoch_from_third_deposit {:?}",
            epoch_from_deposit as f64 / DAY as f64
        );
    }

    rwa_oracle_client.set_price_data(&price, &env.ledger().timestamp());
    yld_nft_client.approve(
        &system.alice,
        &system.core,
        &first_deposit_id,
        &(system.env.ledger().sequence() + 5),
    );
    usst_token_client.approve(
        &system.alice,
        &system.core,
        &(deposit_amount as i128),
        &(system.env.ledger().sequence() + 5),
    );
    asset_issuer.withdraw(&system.alice, &first_deposit_id, &None);

    println!(
        "5, Current Ledger Info {:?}, {:?}",
        system.env.ledger().sequence(),
        system.env.ledger().timestamp()
    );
    system.env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + (DAY / 5) as u32,
        timestamp: env.ledger().timestamp() + DAY,
        ..system.env.ledger().get()
    });

    {
        let deposit_metadata = yld_nft_client.get_nft_data(&first_deposit_id).unwrap();
        let epoch_from_deposit = env.ledger().timestamp() - deposit_metadata.deposit_timestamp;
        println!(
            " => epoch_from_first_deposit {:?}",
            epoch_from_deposit as f64 / DAY as f64
        );

        let deposit_metadata = yld_nft_client.get_nft_data(&second_deposit_id).unwrap();
        let epoch_from_deposit = env.ledger().timestamp() - deposit_metadata.deposit_timestamp;
        println!(
            " => epoch_from_second_deposit {:?}",
            epoch_from_deposit as f64 / DAY as f64
        );

        let deposit_metadata = yld_nft_client.get_nft_data(&third_deposit_id).unwrap();
        let epoch_from_deposit = env.ledger().timestamp() - deposit_metadata.deposit_timestamp;
        println!(
            " => epoch_from_third_deposit {:?}",
            epoch_from_deposit as f64 / DAY as f64
        );
    }

    rwa_oracle_client.set_price_data(&price, &env.ledger().timestamp());
    yld_nft_client.approve(
        &system.alice,
        &system.core,
        &second_deposit_id,
        &(system.env.ledger().sequence() + 5),
    );
    usst_token_client.approve(
        &system.alice,
        &system.core,
        &(deposit_amount as i128),
        &(system.env.ledger().sequence() + 5),
    );
    asset_issuer.withdraw(&system.alice, &second_deposit_id, &None);

    rwa_oracle_client.set_price_data(&price, &env.ledger().timestamp());
    yld_nft_client.approve(
        &system.alice,
        &system.core,
        &third_deposit_id,
        &(system.env.ledger().sequence() + 5),
    );
    usst_token_client.approve(
        &system.alice,
        &system.core,
        &(deposit_amount as i128),
        &(system.env.ledger().sequence() + 5),
    );

    asset_issuer.withdraw(&system.alice, &third_deposit_id, &None);
}

#[test]
#[should_panic(expected = "STBL_Asset_WithdrawDurationNotReached")]
fn test_withdraw_asset_before_yield_duration() {
    let system = TestIntegratedSystem::deploy();
    let env = &system.env;

    let register_client = register::StblRegisterClient::new(env, &system.registry);

    let benji_token = env.register(stbl_token::StblToken, (system.admin.clone(),));
    let benji_token_client = StblTokenClient::new(env, &benji_token);
    system.grant_minting_access(&benji_token, &system.admin);

    let asset_name: String = String::from_str(&env, "BenJi");
    let description: String = String::from_str(&env, "Franklin OnChain U.S. Government Money Fund");
    // 1️⃣ Add asset
    let asset_id: u64 =
        register_client.add_asset(&system.admin, &asset_name, &description, &1, &1, &true);
    assert_eq!(asset_id, 1);

    // --- Asset contracts ---
    let rwa_oracle = env.register(rwa_oracle::RwaOracle, (system.admin.clone(),));
    let rwa_oracle_client = ExternalOracleClient::new(env, &rwa_oracle);
    let price: u128 = 1000_000_000;
    rwa_oracle_client.set_price_data(&price, &env.ledger().timestamp());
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

    let issuer = env.register(
        asset_issuer::AssetIssuer,
        (system.admin.clone(), system.registry.clone(), asset_id),
    );

    let vault = env.register(
        asset_vault::AssetVault,
        (system.admin.clone(), system.registry.clone(), asset_id),
    );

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
            vault.clone(),
            oracle.clone(),
        ],
        &10,
        &u128::pow(10, 24),
        &fees,
        &(DAY * 3),
        &DAY,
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

    println!(
        "1, Current Ledger Info {:?}, {:?}",
        system.env.ledger().sequence(),
        system.env.ledger().timestamp()
    );
    system.env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + 2,
        timestamp: env.ledger().timestamp() + 10,
        ..system.env.ledger().get()
    });
    let deposit_amount: u128 = u128::pow(10, 20);
    benji_token_client.approve(
        &system.alice,
        &vault,
        &(deposit_amount as i128),
        &(env.ledger().sequence() + 60),
    );
    // 4️⃣ Deposit Issuer Token to Mint Usst (core → usst + yld)
    env.cost_estimate().budget().reset_unlimited();
    let first_deposit_id = asset_issuer.deposit(&system.alice, &deposit_amount, &None);

    assert_eq!(first_deposit_id, 1);

    let cpu = env.cost_estimate().budget().cpu_instruction_cost();
    let mem = env.cost_estimate().budget().memory_bytes_cost();

    println!("CPU instructions used: {}", cpu);
    println!("Memory bytes used: {}", mem);

    assert!(cpu < 3_000_000, "deposit gas too high");
    assert!(mem < 500_000, "deposit memory too high");

    {
        let deposit_metadata = yld_nft_client.get_nft_data(&first_deposit_id).unwrap();
        let epoch_from_deposit = env.ledger().timestamp() - deposit_metadata.deposit_timestamp;
        println!(
            "epoch_from_first_deposit {:?}",
            epoch_from_deposit as f64 / DAY as f64
        );
    }

    rwa_oracle_client.set_price_data(&price, &env.ledger().timestamp());
    yld_nft_client.approve(
        &system.alice,
        &system.core,
        &first_deposit_id,
        &(system.env.ledger().sequence() + 5),
    );
    usst_token_client.approve(
        &system.alice,
        &system.core,
        &(deposit_amount as i128),
        &(system.env.ledger().sequence() + 5),
    );
    asset_issuer.withdraw(&system.alice, &first_deposit_id, &None);
}

#[test]
#[should_panic(expected = "STBL_SlippageExceeded")]
fn test_withdraw_pt_asset_with_slippage_exceeded() {
    let system = TestIntegratedSystem::deploy();
    let env = &system.env;

    let register_client = register::StblRegisterClient::new(env, &system.registry);

    let benji_token = env.register(stbl_token::StblToken, (system.admin.clone(),));
    let benji_token_client = StblTokenClient::new(env, &benji_token);
    system.grant_minting_access(&benji_token, &system.admin);

    let asset_name: String = String::from_str(&env, "BenJi");
    let description: String = String::from_str(&env, "Franklin OnChain U.S. Government Money Fund");
    // 1️⃣ Add asset
    let asset_id: u64 =
        register_client.add_asset(&system.admin, &asset_name, &description, &1, &2, &true);
    assert_eq!(asset_id, 1);

    // --- Asset contracts ---
    let rwa_oracle = env.register(rwa_oracle::RwaOracle, (system.admin.clone(),));
    let rwa_oracle_client = ExternalOracleClient::new(env, &rwa_oracle);
    let price: u128 = 1000_000_000;
    rwa_oracle_client.set_price_data(&price, &env.ledger().timestamp());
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

    let issuer = env.register(
        asset_issuer::AssetIssuer,
        (system.admin.clone(), system.registry.clone(), asset_id),
    );

    let vault = env.register(
        asset_vault::AssetVault,
        (system.admin.clone(), system.registry.clone(), asset_id),
    );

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
            vault.clone(),
            oracle.clone(),
        ],
        &10,
        &u128::pow(10, 24),
        &fees,
        &(DAY * 3),
        &DAY,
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

    println!(
        "1, Current Ledger Info {:?}, {:?}",
        system.env.ledger().sequence(),
        system.env.ledger().timestamp()
    );
    system.env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + 2,
        timestamp: env.ledger().timestamp() + 10,
        ..system.env.ledger().get()
    });
    let deposit_amount: u128 = u128::pow(10, 20);
    benji_token_client.approve(
        &system.alice,
        &vault,
        &(deposit_amount as i128),
        &(env.ledger().sequence() + 60),
    );
    // 4️⃣ Deposit Issuer Token to Mint Usst (core → usst + yld)
    env.cost_estimate().budget().reset_unlimited();
    let first_deposit_id = asset_issuer.deposit(&system.alice, &deposit_amount, &None);

    assert_eq!(first_deposit_id, 1);

    system.env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + (DAY / 5) as u32,
        timestamp: env.ledger().timestamp() + DAY,
        ..system.env.ledger().get()
    });

    rwa_oracle_client.set_price_data(&price, &env.ledger().timestamp());
    yld_nft_client.approve(
        &system.alice,
        &system.core,
        &first_deposit_id,
        &(system.env.ledger().sequence() + 5),
    );
    usst_token_client.approve(
        &system.alice,
        &system.core,
        &(deposit_amount as i128),
        &(system.env.ledger().sequence() + 5),
    );
    asset_issuer.withdraw(&system.alice, &first_deposit_id, &Some(deposit_amount));
}
