use asset_issuer::{AssetIssuer, AssetIssuerClient};
use integration_tests::TestIntegratedSystem;
use soroban_sdk::testutils::{Ledger, LedgerInfo};
use soroban_sdk::{vec, Bytes, String, Vec};
use stbl_core_interfaces::access_control::AccessControlClient;
use stbl_core_interfaces::vault::VaultClient;
use stbl_core_interfaces::{
    oracle::ExternalOracleClient, stbl_token::StblTokenClient, usst_token::UsstTokenClient,
    yield_distributor::YieldDistributorClient, yld_token::YldTokenClient,
};
use stbl_core_types::{MINTER_ROLE, SPILTTER_ROLE, YD_ROLE};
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
        register_client.add_asset(&system.admin, &asset_name, &description, &1, &1, &true);
    assert_eq!(asset_id, 1);

    // ======================================================
    // 2. Oracle
    // ======================================================
    let rwa_oracle = env.register(rwa_oracle::RwaOracle, (system.admin.clone(),));
    let rwa_oracle_client = ExternalOracleClient::new(env, &rwa_oracle);
    rwa_oracle_client.set_price_data(&1_000_000_000);

    let oracle = env.register(
        asset_oracle::AssetOracle,
        (system.admin.clone(), rwa_oracle.clone(), &9u32, &60u64),
    );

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
        &String::from_str(env, SPILTTER_ROLE),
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
    let usst = UsstTokenClient::new(env, &system.usst);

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
        rwa_oracle_client.set_price_data(&price);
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
    assert_eq!(
        new_1st_alice_metadata.deposit_fee_amount,
        new_2nd_alice_metadata.deposit_fee_amount
    );
    assert_ne!(
        new_1st_alice_metadata.deposit_fee_amount,
        new_3rd_alice_metadata.deposit_fee_amount
    );
    assert_eq!(
        old_alice_yld_metadata.deposit_fee_amount,
        (new_1st_alice_metadata.deposit_fee_amount
            + new_2nd_alice_metadata.deposit_fee_amount
            + new_3rd_alice_metadata.deposit_fee_amount)
    );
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
    println!("💰 Bob   claimed yield = {}", bob_yield);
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
    assert_ne!(
        new_1st_bob_metadata.deposit_fee_amount,
        new_2nd_bob_metadata.deposit_fee_amount
    );
    assert_eq!(
        old_bob_yld_metadata.deposit_fee_amount,
        (new_1st_bob_metadata.deposit_fee_amount + new_2nd_bob_metadata.deposit_fee_amount)
    );

    println!("✅ Bob YLD NFT Splitted");
    println!("   Bob NFT's Count  = {}", yld.balance(&system.bob));

    assert!(alice_yield > 0);
    assert!(bob_yield > 0);

    // ======================================================
    // 8. Withdraw
    // ======================================================
    let alice_ussegl_before = usst.balance(&system.alice);
    let bob_ussegl_before = usst.balance(&system.bob);

    let alice_token_id: u32 = 3;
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

    let bob_token_id: u32 = 6;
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

    assert!(usst.balance(&system.alice) < alice_ussegl_before);
    assert!(usst.balance(&system.bob) < bob_ussegl_before);

    // ======================================================
    // 9. Gas / memory report
    // ======================================================
    let cpu = env.cost_estimate().budget().cpu_instruction_cost();
    let mem = env.cost_estimate().budget().memory_bytes_cost();

    println!("⛽ CPU used   : {}", cpu);
    println!("🧠 Memory used: {}", mem);

    assert!(cpu < 5_000_000);
    assert!(mem < 800_000);
}
