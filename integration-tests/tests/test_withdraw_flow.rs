use asset_issuer::{AssetIssuer, AssetIssuerClient};
use integration_tests::TestIntegratedSystem;
use soroban_sdk::testutils::{Ledger, LedgerInfo};
use soroban_sdk::{vec, Address, Bytes, String, Vec};
use stbl_core_interfaces::{
    oracle::{AssetOracleClient, ExternalOracleClient},
    stbl_token::StblTokenClient,
    usst_token::UsstTokenClient,
    yld_token::YldTokenClient,
};
use stbl_core_types::asset_definition::{AssetDefinition, AssetStatus};

const MINUTE: u64 = 60;
const HOUR: u64 = MINUTE * 60;
const DAY: u64 = HOUR * 24;
const DEPOSIT_AMOUNT: u128 = u128::pow(10, 20);

fn run_setup_till_first_deposit(contract_type: u32) -> (TestIntegratedSystem, Address) {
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
    let asset_id: u64 = register_client.add_asset(
        &system.admin,
        &asset_name,
        &description,
        &1,
        &contract_type,
        &true,
    );
    assert_eq!(asset_id, 1);

    // --- Asset contracts ---
    let rwa_oracle = env.register(rwa_oracle::RwaOracle, (system.admin.clone(),));
    let rwa_oracle_client = ExternalOracleClient::new(env, &rwa_oracle);
    let price: u128 = 1000_000_000;
    rwa_oracle_client.set_price_data(&price);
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
        AssetIssuer,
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

    benji_token_client.approve(
        &system.alice,
        &issuer,
        &(DEPOSIT_AMOUNT as i128),
        &(env.ledger().sequence() + 60),
    );
    // 4️⃣ Deposit Issuer Token to Mint Usst (core → usst + yld)
    env.cost_estimate().budget().reset_unlimited();
    let first_deposit_id = asset_issuer.deposit(&system.alice, &DEPOSIT_AMOUNT, &None);

    assert_eq!(first_deposit_id, 1);

    let cpu = env.cost_estimate().budget().cpu_instruction_cost();
    let mem = env.cost_estimate().budget().memory_bytes_cost();

    println!("CPU instructions used: {}", cpu);
    println!("Memory bytes used: {}", mem);
    (system, asset_issuer.address)
}

#[test]
fn test_withdraw_pt_asset() {
    let (system, issuer) = run_setup_till_first_deposit(2);
    let env = &system.env;
    let register_client = register::StblRegisterClient::new(env, &system.registry);

    let asset_issuer = AssetIssuerClient::new(env, &issuer);
    let asset_id: u64 = asset_issuer.fetch_asset_id();
    let asset_definition: AssetDefinition = register_client.fetch_asset_data(&asset_id).unwrap();
    let oracle_client = AssetOracleClient::new(&env, &asset_definition.oracle);
    let rwa_oracle_addr: Address = oracle_client.get_rwa_oracle();
    let rwa_oracle_client = ExternalOracleClient::new(env, &rwa_oracle_addr);
    let benji_token_client = StblTokenClient::new(env, &asset_definition.token);
    let yld_nft_client = YldTokenClient::new(env, &system.yld);
    let usst_token_client = UsstTokenClient::new(env, &system.usst);
    let price: u128 = 1000_000_000;
    let first_deposit_id: u32 = 1;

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
    rwa_oracle_client.set_price_data(&price);
    benji_token_client.approve(
        &system.alice,
        &issuer,
        &(DEPOSIT_AMOUNT as i128),
        &(env.ledger().sequence() + 60),
    );
    env.cost_estimate().budget().reset_unlimited();
    let second_deposit_id = asset_issuer.deposit(&system.alice, &DEPOSIT_AMOUNT, &None);

    assert_eq!(second_deposit_id, 2);

    let cpu = env.cost_estimate().budget().cpu_instruction_cost();
    let mem = env.cost_estimate().budget().memory_bytes_cost();

    println!("CPU instructions used: {}", cpu);
    println!("Memory bytes used: {}", mem);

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
    rwa_oracle_client.set_price_data(&price);
    benji_token_client.approve(
        &system.alice,
        &issuer,
        &(DEPOSIT_AMOUNT as i128),
        &(env.ledger().sequence() + 60),
    );
    // 4️⃣ Deposit Issuer Token to Mint Usst (core → usst + yld)
    env.cost_estimate().budget().reset_unlimited();
    let third_deposit_id = asset_issuer.deposit(&system.alice, &DEPOSIT_AMOUNT, &None);

    assert_eq!(third_deposit_id, 3);

    let cpu = env.cost_estimate().budget().cpu_instruction_cost();
    let mem = env.cost_estimate().budget().memory_bytes_cost();

    println!("CPU instructions used: {}", cpu);
    println!("Memory bytes used: {}", mem);

    let is_yld_metadata = yld_nft_client.get_nft_data(&third_deposit_id);
    assert_eq!(is_yld_metadata.is_some(), true);
    assert_eq!(
        is_yld_metadata.unwrap().uri,
        String::from_str(env, "base_uri/3")
    );

    assert_eq!(
        benji_token_client.balance(&issuer),
        3 * DEPOSIT_AMOUNT as i128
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

    rwa_oracle_client.set_price_data(&price);
    yld_nft_client.approve(
        &system.alice,
        &system.core,
        &first_deposit_id,
        &(system.env.ledger().sequence() + 5),
    );
    usst_token_client.approve(
        &system.alice,
        &system.core,
        &(DEPOSIT_AMOUNT as i128),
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

    rwa_oracle_client.set_price_data(&price);
    yld_nft_client.approve(
        &system.alice,
        &system.core,
        &second_deposit_id,
        &(system.env.ledger().sequence() + 5),
    );
    usst_token_client.approve(
        &system.alice,
        &system.core,
        &(DEPOSIT_AMOUNT as i128),
        &(system.env.ledger().sequence() + 5),
    );
    asset_issuer.withdraw(&system.alice, &second_deposit_id, &None);

    rwa_oracle_client.set_price_data(&price);
    yld_nft_client.approve(
        &system.alice,
        &system.core,
        &third_deposit_id,
        &(system.env.ledger().sequence() + 5),
    );
    usst_token_client.approve(
        &system.alice,
        &system.core,
        &(DEPOSIT_AMOUNT as i128),
        &(system.env.ledger().sequence() + 5),
    );

    env.cost_estimate().budget().reset_unlimited();
    asset_issuer.withdraw(&system.alice, &third_deposit_id, &None);
    let cpu = env.cost_estimate().budget().cpu_instruction_cost();
    let mem = env.cost_estimate().budget().memory_bytes_cost();
    println!("CPU instructions used: {}", cpu);
    println!("Memory bytes used: {}", mem);
}

#[test]
#[should_panic(expected = "Error(Contract, #413)]")]
fn test_withdraw_lt_asset() {
    let (system, issuer) = run_setup_till_first_deposit(1);
    let env = &system.env;
    let register_client = register::StblRegisterClient::new(env, &system.registry);

    let asset_issuer = AssetIssuerClient::new(env, &issuer);
    let asset_id: u64 = asset_issuer.fetch_asset_id();
    let asset_definition: AssetDefinition = register_client.fetch_asset_data(&asset_id).unwrap();
    let oracle_client = AssetOracleClient::new(&env, &asset_definition.oracle);
    let rwa_oracle_addr: Address = oracle_client.get_rwa_oracle();
    let rwa_oracle_client = ExternalOracleClient::new(env, &rwa_oracle_addr);
    let benji_token_client = StblTokenClient::new(env, &asset_definition.token);
    let yld_nft_client = YldTokenClient::new(env, &system.yld);
    let usst_token_client = UsstTokenClient::new(env, &system.usst);
    let price: u128 = 1000_000_000;
    let first_deposit_id: u32 = 1;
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
    rwa_oracle_client.set_price_data(&price);
    benji_token_client.approve(
        &system.alice,
        &issuer,
        &(DEPOSIT_AMOUNT as i128),
        &(env.ledger().sequence() + 60),
    );
    env.cost_estimate().budget().reset_unlimited();
    let second_deposit_id = asset_issuer.deposit(&system.alice, &DEPOSIT_AMOUNT, &None);

    assert_eq!(second_deposit_id, 2);

    let cpu = env.cost_estimate().budget().cpu_instruction_cost();
    let mem = env.cost_estimate().budget().memory_bytes_cost();

    println!("CPU instructions used: {}", cpu);
    println!("Memory bytes used: {}", mem);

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
    rwa_oracle_client.set_price_data(&price);
    benji_token_client.approve(
        &system.alice,
        &issuer,
        &(DEPOSIT_AMOUNT as i128),
        &(env.ledger().sequence() + 60),
    );
    // 4️⃣ Deposit Issuer Token to Mint Usst (core → usst + yld)
    env.cost_estimate().budget().reset_unlimited();
    let third_deposit_id = asset_issuer.deposit(&system.alice, &DEPOSIT_AMOUNT, &None);

    assert_eq!(third_deposit_id, 3);

    let cpu = env.cost_estimate().budget().cpu_instruction_cost();
    let mem = env.cost_estimate().budget().memory_bytes_cost();

    println!("CPU instructions used: {}", cpu);
    println!("Memory bytes used: {}", mem);

    println!(
        "4, Current Ledger Info {:?}, {:?}",
        system.env.ledger().sequence(),
        system.env.ledger().timestamp()
    );
    system.env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + (DAY / 5) as u32,
        timestamp: env.ledger().timestamp() + DAY + 1,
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

    rwa_oracle_client.set_price_data(&price);
    yld_nft_client.approve(
        &system.alice,
        &system.core,
        &third_deposit_id,
        &(system.env.ledger().sequence() + 5),
    );
    usst_token_client.approve(
        &system.alice,
        &system.core,
        &(3 * DEPOSIT_AMOUNT as i128),
        &(system.env.ledger().sequence() + 5),
    );
    asset_issuer.withdraw(&system.alice, &third_deposit_id, &None);

    yld_nft_client.approve(
        &system.alice,
        &system.core,
        &second_deposit_id,
        &(system.env.ledger().sequence() + 5),
    );
    asset_issuer.withdraw(&system.alice, &second_deposit_id, &None);

    rwa_oracle_client.set_price_data(&price);
    yld_nft_client.approve(
        &system.alice,
        &system.core,
        &first_deposit_id,
        &(system.env.ledger().sequence() + 5),
    );
    usst_token_client.approve(
        &system.alice,
        &system.core,
        &(DEPOSIT_AMOUNT as i128),
        &(system.env.ledger().sequence() + 5),
    );

    asset_issuer.withdraw(&system.alice, &first_deposit_id, &None);
}

#[test]
#[should_panic(expected = "Error(Contract, #412)]")]
fn test_withdraw_asset_before_yield_duration() {
    let (system, asset_issuer) = run_setup_till_first_deposit(1);
    let env = &system.env;
    let register_client = register::StblRegisterClient::new(env, &system.registry);

    let asset_issuer = AssetIssuerClient::new(env, &asset_issuer);
    let asset_id: u64 = asset_issuer.fetch_asset_id();
    let asset_definition: AssetDefinition = register_client.fetch_asset_data(&asset_id).unwrap();
    let oracle_client = AssetOracleClient::new(&env, &asset_definition.oracle);
    let rwa_oracle_addr: Address = oracle_client.get_rwa_oracle();
    let rwa_oracle_client = ExternalOracleClient::new(env, &rwa_oracle_addr);
    let yld_nft_client = YldTokenClient::new(env, &system.yld);
    let usst_token_client = UsstTokenClient::new(env, &system.usst);
    let price: u128 = 1000_000_000;
    let first_deposit_id: u32 = 1;

    {
        let deposit_metadata = yld_nft_client.get_nft_data(&first_deposit_id).unwrap();
        let epoch_from_deposit = env.ledger().timestamp() - deposit_metadata.deposit_timestamp;
        println!(
            "epoch_from_first_deposit {:?}",
            epoch_from_deposit as f64 / DAY as f64
        );
    }

    rwa_oracle_client.set_price_data(&price);
    yld_nft_client.approve(
        &system.alice,
        &system.core,
        &first_deposit_id,
        &(system.env.ledger().sequence() + 5),
    );
    usst_token_client.approve(
        &system.alice,
        &system.core,
        &(DEPOSIT_AMOUNT as i128),
        &(system.env.ledger().sequence() + 5),
    );
    asset_issuer.withdraw(&system.alice, &first_deposit_id, &None);
}

#[test]
#[should_panic(expected = "Error(Contract, #407)]")]
fn test_withdraw_pt_asset_with_slippage_exceeded() {
    let (system, asset_issuer) = run_setup_till_first_deposit(2);
    let env = &system.env;
    let register_client = register::StblRegisterClient::new(env, &system.registry);

    let asset_issuer = AssetIssuerClient::new(env, &asset_issuer);
    let asset_id: u64 = asset_issuer.fetch_asset_id();
    let asset_definition: AssetDefinition = register_client.fetch_asset_data(&asset_id).unwrap();
    let oracle_client = AssetOracleClient::new(&env, &asset_definition.oracle);
    let rwa_oracle_addr: Address = oracle_client.get_rwa_oracle();
    let rwa_oracle_client = ExternalOracleClient::new(env, &rwa_oracle_addr);
    let yld_nft_client = YldTokenClient::new(env, &system.yld);
    let usst_token_client = UsstTokenClient::new(env, &system.usst);
    let price: u128 = 1000_000_000;
    let first_deposit_id: u32 = 1;
    assert_eq!(first_deposit_id, 1);

    system.env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + (DAY / 5) as u32,
        timestamp: env.ledger().timestamp() + DAY,
        ..system.env.ledger().get()
    });

    rwa_oracle_client.set_price_data(&price);
    yld_nft_client.approve(
        &system.alice,
        &system.core,
        &first_deposit_id,
        &(system.env.ledger().sequence() + 5),
    );
    usst_token_client.approve(
        &system.alice,
        &system.core,
        &(DEPOSIT_AMOUNT as i128),
        &(system.env.ledger().sequence() + 5),
    );
    asset_issuer.withdraw(&system.alice, &first_deposit_id, &Some(DEPOSIT_AMOUNT));
}
