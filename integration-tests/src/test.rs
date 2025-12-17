#![cfg(test)]

use asset_issuer::AssetIssuerClient;
use soroban_sdk::{vec, Bytes, String, Vec};

use stbl_core::StblCoreClient;
use stbl_core_interfaces::{
    oracle::{AssetOracleClient, ExternalOracleClient},
    stbl_token::StblTokenClient,
    usst_token::UsstTokenClient,
    yld_token::YldTokenClient,
};
use stbl_core_types::{asset_definition::AssetStatus, DEFAULT_ADMIN_ROLE, UPGRADER_ROLE};

use crate::TestIntegratedSystem;

#[test]
fn test_core_setup() {
    let system = TestIntegratedSystem::deploy();
    let env = &system.env;

    let register_client = register::StblRegisterClient::new(env, &system.registry);
    let core_client = StblCoreClient::new(env, &system.core);

    // Validation of Addresses configured in STBL_CORE contract
    let registry_address = core_client.fetch_registry();
    assert_eq!(registry_address, register_client.address);

    let usst_address = core_client.fetch_usst_token();
    assert_eq!(usst_address, system.usst);

    let yld_address = core_client.fetch_yld_token();
    assert_eq!(yld_address, system.yld);

    // Validation of Addresses configured in STBL_REGISTER contract
    let usst_address = register_client.fetch_usst_token();
    assert_eq!(usst_address, system.usst);

    let yld_address = register_client.fetch_yld_token();
    assert_eq!(yld_address, system.yld);

    // Validation of version and other numerical details
    assert_eq!(register_client.version(), 1);
    assert_eq!(register_client.fetch_counter(), 0);
    assert_eq!(register_client.fetch_asset_data(&1).is_none(), true);
    assert_eq!(register_client.fetch_core(), core_client.address);
    assert_eq!(register_client.fetch_treasury(), system.treasury);

    assert_eq!(
        register_client.has_role(&system.admin, &String::from_str(env, DEFAULT_ADMIN_ROLE)),
        true
    );
    assert_eq!(
        register_client.has_role(&system.admin, &String::from_str(env, UPGRADER_ROLE)),
        true
    );
}

#[test]
fn test_add_and_setup_asset() {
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
        register_client.add_asset(&system.admin, &asset_name, &description, &1, &true);
    assert_eq!(asset_id, 1);

    // --- Asset contracts ---
    let rwa_oracle = env.register(rwa_oracle::RwaOracle, (system.admin.clone(),));
    let rwa_oracle_client = ExternalOracleClient::new(env, &rwa_oracle);
    rwa_oracle_client.set_price_data(&1000_000_000, &env.ledger().timestamp());
    let oracle = env.register(
        asset_oracle::AssetOracle,
        (system.admin.clone(), rwa_oracle.clone()),
    );
    let oracle_client = AssetOracleClient::new(&env, &oracle);
    assert_eq!(oracle_client.is_enabled(), true);
    oracle_client.set_price_decimals(&system.admin, &9);
    oracle_client.set_price_threshold(&system.admin, &60);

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
    let token_id = asset_issuer.deposit(&system.alice, &deposit_amount);

    assert_eq!(token_id, 1);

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
}
