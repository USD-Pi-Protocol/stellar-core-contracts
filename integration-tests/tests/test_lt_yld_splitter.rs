use asset_issuer::{AssetIssuer, AssetIssuerClient};
use integration_tests::TestIntegratedSystem;
use soroban_sdk::testutils::{Ledger, LedgerInfo};
use soroban_sdk::{vec, Bytes, String, Vec};
use stbl_core_interfaces::access_control::AccessControlClient;
use stbl_core_interfaces::vault::VaultClient;
use stbl_core_interfaces::{
    stbl_token::StblTokenClient, yield_distributor::YieldDistributorClient,
    yld_token::YldTokenClient,
};
use stbl_core_types::{MINTER_ROLE, SPLITTER_ROLE, YD_ROLE};
use yld_splitter::{YldSplitter, YldSplitterClient};

#[test]
fn test_lt_asset_yld_splitter_calls() {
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
        register_client.add_asset(&system.admin, &asset_name, &description, &1, &2, &true);
    assert_eq!(asset_id, 1);

    // ======================================================
    // 2. Oracle
    // ======================================================
    let (rwa_oracle, rwa_oracle_client) =
        system.deploy_usdy_oracle(&benji_token, 1_000_000_000, 9, 2_592_000);
    system.update_usdy_price(&rwa_oracle_client, 1_000_000_000 as i128);

    let oracle = env.register(
        asset_oracle::AssetOracle,
        (system.admin.clone(), rwa_oracle.clone(), &9u32, &60u64),
    );
    asset_oracle::AssetOracleClient::new(env, &oracle).setup_asset(&system.admin, &benji_token);

    // ======================================================
    // 3. Issuer / YLD Splitter / Distributor
    // ======================================================
    let yld_splitter = env.register(YldSplitter, (system.admin.clone(), system.registry.clone()));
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
    issuer_access_control_client.grant_role(
        &system.admin,
        &yld_splitter,
        &String::from_str(env, SPLITTER_ROLE),
    );
    let yld_access_control_client = AccessControlClient::new(env, &system.yld);
    yld_access_control_client.grant_role(
        &system.admin,
        &yld_splitter,
        &String::from_str(env, MINTER_ROLE),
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

    system.mint_tokens(&benji_token);

    system.env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + 1 as u32,
        timestamp: env.ledger().timestamp() + 5,
        ..system.env.ledger().get()
    });
    let deposit_amount: u128 = u128::from(1000u128) * u128::pow(10, benji_decimals);

    benji_token_client.approve(&system.alice, &vault, &(deposit_amount as i128), &60);
    benji_token_client.approve(&system.bob, &vault, &(deposit_amount as i128), &60);

    // ======================================================
    // 5. Deposits (Alice + Bob)
    // ======================================================
    env.cost_estimate().budget().reset_unlimited();

    let alice_token_id = asset_issuer.deposit(&system.alice, &deposit_amount, &None);
    let bob_token_id = asset_issuer.deposit(&system.bob, &deposit_amount, &None);

    assert_eq!(alice_token_id, 1);
    assert_eq!(bob_token_id, 2);

    println!("✅ Deposits completed");
    println!("   Alice NFT ID = {}", alice_token_id);
    println!("   Bob   NFT ID = {}", bob_token_id);
    let alice_nft_count = yld.balance(&system.alice);
    let bob_nft_count = yld.balance(&system.bob);
    assert_eq!(alice_nft_count, 1);
    assert_eq!(bob_nft_count, 1);

    // ======================================================
    // 6. Simulate 2 months of yield
    // ======================================================
    let distributor_client: YieldDistributorClient = YieldDistributorClient::new(env, &distributor);
    let asset_vault_client: VaultClient = VaultClient::new(env, &vault);

    let mut price: u128 = 1_000_000_000;
    for _ in 1..=2 {
        system.env.ledger().set(LedgerInfo {
            sequence_number: env.ledger().sequence() + (3605 / 5) as u32,
            timestamp: env.ledger().timestamp() + 3605 as u64,
            ..system.env.ledger().get()
        });
        price += price / 100;
        system.update_usdy_price(&rwa_oracle_client, price as i128);
        asset_vault_client.distribute_yield(&system.treasury);
    }

    // ======================================================
    // 6. Split Alice YLD by Count & Bob YLD by Ratio (Need to Claim yield Before Calling Split call)
    // ======================================================
    let yld_splitter_client = YldSplitterClient::new(env, &yld_splitter);
    yld.approve(
        &system.alice,
        &yld_splitter,
        &alice_token_id,
        &(system.env.ledger().sequence() + 5),
    );
    let split_count: u32 = 3;
    let response = yld_splitter_client.try_split_yld(
        &system.alice,
        &asset_id,
        &alice_token_id,
        &split_count,
        &0,
        &true,
    );
    assert_eq!(response.is_err(), true);

    let old_alice_yld_metadata = yld.get_nft_data(&alice_token_id).unwrap();

    let alice_yield = distributor_client.claim(&system.alice, &(alice_token_id as u64));
    println!("💰 Alice claimed yield = {}", alice_yield);
    assert_eq!(yld.balance(&system.alice), 1);
    let nft_counter = yld.get_nft_counter();
    yld_splitter_client.split_yld(
        &system.alice,
        &asset_id,
        &alice_token_id,
        &split_count,
        &0,
        &true,
    );
    assert_eq!(yld.balance(&system.alice), 3);
    let new_1st_alice_metadata = yld.get_nft_data(&(nft_counter + 1)).unwrap();
    let new_2nd_alice_metadata = yld.get_nft_data(&(nft_counter + 2)).unwrap();
    let new_3rd_alice_metadata = yld.get_nft_data(&(nft_counter + 3)).unwrap();

    let new_alice = vec![
        env,
        new_1st_alice_metadata.clone(),
        new_2nd_alice_metadata.clone(),
        new_3rd_alice_metadata.clone(),
    ];

    // Asset Value Conservation
    let total_asset: u128 = new_alice.iter().map(|m| m.asset_value).sum();
    assert_eq!(total_asset, old_alice_yld_metadata.asset_value);

    // Stable Gross
    let total_gross: u128 = new_alice.iter().map(|m| m.stable_value_gross).sum();
    assert_eq!(total_gross, old_alice_yld_metadata.stable_value_gross);

    // Stable Net
    let total_net: u128 = new_alice.iter().map(|m| m.stable_value_net).sum();
    assert_eq!(total_net, old_alice_yld_metadata.stable_value_net);

    // Deposit Fee
    let total_deposit_fee: u128 = new_alice.iter().map(|m| m.deposit_fee_amount).sum();
    assert_eq!(total_deposit_fee, old_alice_yld_metadata.deposit_fee_amount);

    // Haircut
    let total_haircut: u128 = new_alice.iter().map(|m| m.haircut_amount).sum();
    assert_eq!(total_haircut, old_alice_yld_metadata.haircut_amount);

    // Haircut Amount Asset Value
    let total_haircut: u128 = new_alice.iter().map(|m| m.haircut_amount_asset_value).sum();
    assert_eq!(
        total_haircut,
        old_alice_yld_metadata.haircut_amount_asset_value
    );

    // Withdraw Fee
    let total_withdraw_fee: u128 = new_alice.iter().map(|m| m.withdraw_fee_amount).sum();
    assert_eq!(
        total_withdraw_fee,
        old_alice_yld_metadata.withdraw_fee_amount
    );

    // Insurance
    let total_insurance: u128 = new_alice.iter().map(|m| m.insurance_fee_amount).sum();
    assert_eq!(total_insurance, old_alice_yld_metadata.insurance_fee_amount);
    println!("✅ Alice YLD NFT Splitted");
    println!("   Alice NFT's Count  = {}", yld.balance(&system.alice));

    yld.approve(
        &system.bob,
        &yld_splitter,
        &bob_token_id,
        &(system.env.ledger().sequence() + 5),
    );
    let split_ratio: u32 = 1500;
    let response = yld_splitter_client.try_split_yld(
        &system.bob,
        &asset_id,
        &bob_token_id,
        &split_count,
        &split_ratio,
        &false,
    );
    assert_eq!(response.is_err(), true);

    let old_bob_yld_metadata = yld.get_nft_data(&bob_token_id).unwrap();
    let nft_counter = yld.get_nft_counter();
    let bob_yield = distributor_client.claim(&system.bob, &(bob_token_id as u64));
    println!("💰 Bob claimed yield = {}", bob_yield);
    yld_splitter_client.split_yld(
        &system.bob,
        &asset_id,
        &bob_token_id,
        &split_count,
        &split_ratio,
        &false,
    );

    assert_eq!(yld.balance(&system.bob), 2);
    let new_1st_bob_metadata = yld.get_nft_data(&(nft_counter + 1)).unwrap();
    let new_2nd_bob_metadata = yld.get_nft_data(&(nft_counter + 2)).unwrap();

    let new_bob = vec![
        env,
        new_1st_bob_metadata.clone(),
        new_2nd_bob_metadata.clone(),
    ];

    let expected_first = (old_bob_yld_metadata.asset_value * split_ratio as u128) / 10000;
    assert!(new_1st_bob_metadata.asset_value == expected_first);

    // Asset Value Conservation
    let total_asset: u128 = new_bob.iter().map(|m| m.asset_value).sum();
    assert_eq!(total_asset, old_bob_yld_metadata.asset_value);

    // Stable Gross
    let total_gross: u128 = new_bob.iter().map(|m| m.stable_value_gross).sum();
    assert_eq!(total_gross, old_bob_yld_metadata.stable_value_gross);

    // Stable Net
    let total_net: u128 = new_bob.iter().map(|m| m.stable_value_net).sum();
    assert_eq!(total_net, old_bob_yld_metadata.stable_value_net);

    // Deposit Fee
    let total_deposit_fee: u128 = new_bob.iter().map(|m| m.deposit_fee_amount).sum();
    assert_eq!(total_deposit_fee, old_bob_yld_metadata.deposit_fee_amount);

    // Haircut
    let total_haircut: u128 = new_bob.iter().map(|m| m.haircut_amount).sum();
    assert_eq!(total_haircut, old_bob_yld_metadata.haircut_amount);

    // Haircut Amount Asset Value
    let total_haircut: u128 = new_bob.iter().map(|m| m.haircut_amount_asset_value).sum();
    assert_eq!(
        total_haircut,
        old_bob_yld_metadata.haircut_amount_asset_value
    );

    // Withdraw Fee
    let total_withdraw_fee: u128 = new_bob.iter().map(|m| m.withdraw_fee_amount).sum();
    assert_eq!(total_withdraw_fee, old_bob_yld_metadata.withdraw_fee_amount);

    // Insurance
    let total_insurance: u128 = new_alice.iter().map(|m| m.insurance_fee_amount).sum();
    assert_eq!(total_insurance, old_bob_yld_metadata.insurance_fee_amount);

    println!("✅ Bob YLD NFT Splitted");
    println!("   Bob NFT's Count  = {}", yld.balance(&system.bob));

    assert!(alice_yield > 0);
    assert!(bob_yield > 0);
}

#[test]
fn test_fake_lt_asset_yld_splitter_calls() {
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
        register_client.add_asset(&system.admin, &asset_name, &description, &1, &2, &true);
    assert_eq!(asset_id, 1);

    // ======================================================
    // 2. Oracle
    // ======================================================
    let (rwa_oracle, rwa_oracle_client) =
        system.deploy_usdy_oracle(&benji_token, 1_000_000_000, 9, 2_592_000);
    system.update_usdy_price(&rwa_oracle_client, 1_000_000_000 as i128);

    let oracle = env.register(
        asset_oracle::AssetOracle,
        (system.admin.clone(), rwa_oracle.clone(), &9u32, &60u64),
    );
    asset_oracle::AssetOracleClient::new(env, &oracle).setup_asset(&system.admin, &benji_token);

    // ======================================================
    // 3. Issuer / YLD Splitter / Distributor
    // ======================================================
    let yld_splitter = system.admin.clone();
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
    issuer_access_control_client.grant_role(
        &system.admin,
        &yld_splitter,
        &String::from_str(env, SPLITTER_ROLE),
    );
    let yld_access_control_client = AccessControlClient::new(env, &system.yld);
    yld_access_control_client.grant_role(
        &system.admin,
        &yld_splitter,
        &String::from_str(env, MINTER_ROLE),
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

    system.mint_tokens(&benji_token);

    system.env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + 1 as u32,
        timestamp: env.ledger().timestamp() + 5,
        ..system.env.ledger().get()
    });
    let deposit_amount: u128 = u128::from(1000u128) * u128::pow(10, benji_decimals);

    benji_token_client.approve(&system.alice, &vault, &(deposit_amount as i128), &60);
    benji_token_client.approve(&system.bob, &vault, &(deposit_amount as i128), &60);

    // ======================================================
    // 5. Deposits (Alice + Bob)
    // ======================================================
    env.cost_estimate().budget().reset_unlimited();

    let alice_token_id = asset_issuer.deposit(&system.alice, &deposit_amount, &None);
    let bob_token_id = asset_issuer.deposit(&system.bob, &deposit_amount, &None);

    assert_eq!(alice_token_id, 1);
    assert_eq!(bob_token_id, 2);

    println!("✅ Deposits completed");
    println!("   Alice NFT ID = {}", alice_token_id);
    println!("   Bob   NFT ID = {}", bob_token_id);
    let alice_nft_count = yld.balance(&system.alice);
    let bob_nft_count = yld.balance(&system.bob);
    assert_eq!(alice_nft_count, 1);
    assert_eq!(bob_nft_count, 1);

    // ======================================================
    // 6. Simulate 2 months of yield
    // ======================================================
    let distributor_client: YieldDistributorClient = YieldDistributorClient::new(env, &distributor);
    let asset_vault_client: VaultClient = VaultClient::new(env, &vault);

    let mut price: u128 = 1_000_000_000;
    for _ in 1..=2 {
        system.env.ledger().set(LedgerInfo {
            sequence_number: env.ledger().sequence() + (3605 / 5) as u32,
            timestamp: env.ledger().timestamp() + 3605 as u64,
            ..system.env.ledger().get()
        });
        price += price / 100;
        system.update_usdy_price(&rwa_oracle_client, price as i128);
        asset_vault_client.distribute_yield(&system.treasury);
    }

    // ======================================================
    // 6. Split Alice YLD by Count & Bob YLD by Ratio (Need to Claim yield Before Calling Split call)
    // ======================================================
    let old_alice_yld_metadata = yld.get_nft_data(&alice_token_id).unwrap();

    let alice_yield = distributor_client.claim(&system.alice, &(alice_token_id as u64));
    println!("💰 Alice claimed yield = {}", alice_yield);
    assert_eq!(yld.balance(&system.alice), 1);
    let _nft_counter = yld.get_nft_counter();
    let issuer_client = AssetIssuerClient::new(env, &issuer);
    assert_eq!(
        issuer_client
            .try_modify_staking(
                &yld_splitter,
                &vec![&env, alice_token_id, alice_token_id],
                &vec![
                    &env,
                    old_alice_yld_metadata.asset_value,
                    old_alice_yld_metadata.asset_value
                ],
                &vec![&env, false, true],
            )
            .is_err(),
        true
    );
}
