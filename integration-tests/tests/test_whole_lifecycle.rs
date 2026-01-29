use asset_issuer::AssetIssuerClient;
use integration_tests::TestIntegratedSystem;
use soroban_sdk::testutils::{Ledger, LedgerInfo};
use soroban_sdk::{vec, Address, Bytes, String, Vec};
use stbl_core_interfaces::vault::VaultClient;
use stbl_core_interfaces::{
    oracle::{AssetOracleClient, ExternalOracleClient},
    stbl_token::StblTokenClient,
    usst_token::UsstTokenClient,
    yield_distributor::{self, YieldDistributorClient},
    yld_token::YldTokenClient,
};
use stbl_core_types::asset_definition::{AssetDefinition, AssetStatus};

const MINUTE: u64 = 60;
const HOUR: u64 = MINUTE * 60;
const DAY: u64 = HOUR * 24;
const DEPOSIT_AMOUNT: u128 = u128::pow(10, 20);

#[test]
fn test_deposit_yield_and_withdraw_flow() {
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
    rwa_oracle_client.set_price_data(&1_000_000_000, &env.ledger().timestamp());

    let oracle = env.register(
        asset_oracle::AssetOracle,
        (system.admin.clone(), rwa_oracle.clone(), &9u32, &60u64),
    );

    // ======================================================
    // 3. Issuer / Vault / Distributor
    // ======================================================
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

    register_client.setup_asset(
        &system.admin,
        &asset_id,
        &vec![
            env,
            benji_token.clone(),
            issuer.clone(),
            distributor.clone(),
            vault.clone(),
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

    // ======================================================
    // 6. Simulate 2 months of yield
    // ======================================================
    let distributor_client: YieldDistributorClient = YieldDistributorClient::new(env, &distributor);
    let asset_vault_client: VaultClient = VaultClient::new(env, &vault);

    let mut price: u128 = 1_000_000_000;
    for month in 1..=2 {
        system.env.ledger().set(LedgerInfo {
            sequence_number: env.ledger().sequence() + (3605 / 5) as u32,
            timestamp: env.ledger().timestamp() + 3605 as u64,
            ..system.env.ledger().get()
        });
        price = price + 100_000_000;
        rwa_oracle_client.set_price_data(&price, &env.ledger().timestamp());
        let yield_amount: u128 = u128::from(10u128) * u128::pow(10, benji_decimals); // mock yield per month

        asset_vault_client.distribute_yield(&system.treasury);

        println!("📈 Month {} yield distributed: {}", month, yield_amount);
    }

    // ======================================================
    // 7. Claim yield
    // ======================================================
    let alice_yield = distributor_client.claim(&system.alice, &(alice_token_id as u64));
    let bob_yield = distributor_client.claim(&system.bob, &(bob_token_id as u64));

    println!("💰 Alice claimed yield = {}", alice_yield);
    println!("💰 Bob   claimed yield = {}", bob_yield);

    assert!(alice_yield > 0);
    assert!(bob_yield > 0);

    // ======================================================
    // 8. Withdraw
    // ======================================================
    let alice_ussegl_before = usst.balance(&system.alice);
    let bob_ussegl_before = usst.balance(&system.bob);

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

    asset_vault_client.withdraw_fees(&system.treasury);
}
