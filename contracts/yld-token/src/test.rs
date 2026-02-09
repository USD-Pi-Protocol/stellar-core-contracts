#![cfg(test)]

extern crate std;

use crate::{YldToken, YldTokenClient, MINTER_ROLE, PAUSE_ROLE};
use soroban_sdk::{Address, Bytes, Env, String};
use stbl_core_types::{
    asset_definition::{FeeStruct, YLDMetadata},
    UPGRADER_ROLE,
};

// Dummy addresses for testing
pub const ADMIN: &str = "GABE6NH6YU2TQWQGKPHBQ52F5YTT5LZCML6OSK7FTE4Q2BXI3D4KGCLL";
pub const USER1: &str = "CCQSMLMMROOHOUOE3UG3ANVBMS3FAIIJE7H22SYESCDD57TDCNUX4DX2";

fn addr(env: &Env, s: &str) -> Address {
    Address::from_str(env, s)
}

#[test]
fn test_constructor_and_metadata() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = addr(&env, ADMIN);

    let base_uri: String = String::from_str(&env, "baase_uri");
    let contract_id = env.register(YldToken, (admin.clone(), base_uri));
    let client = YldTokenClient::new(&env, &contract_id);

    assert_eq!(
        client.name(),
        String::from_str(&env, "STBL_YLD - Yield Bearing NFT")
    );
    assert_eq!(client.symbol(), String::from_str(&env, "YLD"));
}

#[test]
fn test_mint_nft_feature() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = addr(&env, ADMIN);
    let user1 = addr(&env, USER1);

    let base_uri: String = String::from_str(&env, "base_uri");
    let contract_id = env.register(YldToken, (admin.clone(), base_uri));
    let client = YldTokenClient::new(&env, &contract_id);

    // Grant MINTER role
    client.grant_role(&admin, &admin, &String::from_str(&env, MINTER_ROLE));
    client.grant_role(&admin, &admin, &String::from_str(&env, PAUSE_ROLE));

    // Mint 1000 tokens
    let yld_metadata: YLDMetadata = YLDMetadata {
        asset_id: 1,
        uri: String::from_str(&env, "uri"),
        asset_value: 1,
        stable_value_gross: 1,
        stable_value_net: 1,
        deposit_timestamp: 1,
        deposit_fee_amount: 1,
        haircut_amount: 1,
        haircut_amount_asset_value: 1,
        withdraw_fee_amount: 1,
        insurance_fee_amount: 1,
        fees: FeeStruct {
            deposit_fee: 1,
            hair_cut: 1,
            withdraw_fee: 1,
            insurance_fee: 1,
            duration: 1,
            yield_duration: 1,
        },
        additional_buffer: Bytes::new(&env),
        is_disabled: false,
    };
    let token_id: u32 = client.mint(&admin, &user1, &yld_metadata);

    assert_eq!(client.balance(&user1), 1);
    assert_eq!(client.owner_of(&token_id), user1);
    assert_eq!(client.try_owner_of(&2).is_err(), true);

    // Should fail mint due to Access Control
    assert_eq!(
        client.try_mint(&user1, &user1, &yld_metadata).is_err(),
        true
    );
}

#[test]
fn test_pause_feature() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = addr(&env, ADMIN);
    let user1 = addr(&env, USER1);

    let base_uri: String = String::from_str(&env, "base_uri");
    let contract_id = env.register(YldToken, (admin.clone(), base_uri));
    let client = YldTokenClient::new(&env, &contract_id);

    // Grant MINTER role
    client.grant_role(&admin, &admin, &String::from_str(&env, MINTER_ROLE));
    client.grant_role(&admin, &admin, &String::from_str(&env, PAUSE_ROLE));

    // Mint tokens
    let yld_metadata: YLDMetadata = YLDMetadata {
        asset_id: 1,
        uri: String::from_str(&env, "uri"),
        asset_value: 1,
        stable_value_gross: 1,
        stable_value_net: 1,
        deposit_timestamp: 1,
        deposit_fee_amount: 1,
        haircut_amount: 1,
        haircut_amount_asset_value: 1,
        withdraw_fee_amount: 1,
        insurance_fee_amount: 1,
        fees: FeeStruct {
            deposit_fee: 1,
            hair_cut: 1,
            withdraw_fee: 1,
            insurance_fee: 1,
            duration: 1,
            yield_duration: 1,
        },
        additional_buffer: Bytes::new(&env),
        is_disabled: false,
    };
    client.pause(&admin);

    // Should fail mint due to Paused State
    assert_eq!(
        client.try_mint(&user1, &user1, &yld_metadata).is_err(),
        true
    );

    // Should fail burn due to Paused State
    assert_eq!(client.try_burn(&admin, &user1, &1).is_err(), true);

    // Should fail enable NFT to Paused State
    assert_eq!(client.try_enable_nft(&admin, &1).is_err(), true);

    // Should fail Disable due to Paused State
    assert_eq!(client.try_disable_nft(&admin, &1).is_err(), true);
}

#[test]
fn test_base_uri() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = addr(&env, ADMIN);

    let base_uri: String = String::from_str(&env, "base_uri");
    let contract_id = env.register(YldToken, (admin.clone(), base_uri.clone()));
    let client = YldTokenClient::new(&env, &contract_id);

    let base_uri: String = String::from_str(&env, "base_uri/15");
    assert_eq!(
        client.get_token_url(&String::from_str(&env, "15")),
        base_uri
    );

    let new_base_uri: String = String::from_str(&env, "base_uri/anime");
    client.set_base_uri(&admin, &new_base_uri);
    let base_uri: String = String::from_str(&env, "base_uri/anime/1234");
    assert_eq!(
        client.get_token_url(&String::from_str(&env, "1234")),
        base_uri
    );
}

#[test]
#[should_panic(expected = "Error(Contract, #341)]")]
fn test_disable_and_transfer() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = addr(&env, ADMIN);
    let user1 = addr(&env, USER1);

    let base_uri: String = String::from_str(&env, "base_uri");
    let contract_id = env.register(YldToken, (admin.clone(), base_uri));
    let client = YldTokenClient::new(&env, &contract_id);

    // Grant MINTER role
    client.grant_role(&admin, &admin, &String::from_str(&env, MINTER_ROLE));
    client.grant_role(&admin, &admin, &String::from_str(&env, PAUSE_ROLE));

    // Mint tokens
    let yld_metadata: YLDMetadata = YLDMetadata {
        asset_id: 1,
        uri: String::from_str(&env, "uri"),
        asset_value: 1,
        stable_value_gross: 1,
        stable_value_net: 1,
        deposit_timestamp: 1,
        deposit_fee_amount: 1,
        haircut_amount: 1,
        haircut_amount_asset_value: 1,
        withdraw_fee_amount: 1,
        insurance_fee_amount: 1,
        fees: FeeStruct {
            deposit_fee: 1,
            hair_cut: 1,
            withdraw_fee: 1,
            insurance_fee: 1,
            duration: 1,
            yield_duration: 1,
        },
        additional_buffer: Bytes::new(&env),
        is_disabled: false,
    };

    let token_id: u32 = client.mint(&admin, &user1, &yld_metadata);

    client.disable_nft(&admin, &token_id);

    client.transfer(&user1, &admin, &token_id);
}

#[test]
#[should_panic(expected = "Error(Contract, #341)]")]
fn test_disable_and_transfer_from() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = addr(&env, ADMIN);
    let user1 = addr(&env, USER1);

    let base_uri: String = String::from_str(&env, "base_uri");
    let contract_id = env.register(YldToken, (admin.clone(), base_uri));
    let client = YldTokenClient::new(&env, &contract_id);

    // Grant MINTER role
    client.grant_role(&admin, &admin, &String::from_str(&env, MINTER_ROLE));
    client.grant_role(&admin, &admin, &String::from_str(&env, PAUSE_ROLE));

    // Mint tokens
    let yld_metadata: YLDMetadata = YLDMetadata {
        asset_id: 1,
        uri: String::from_str(&env, "uri"),
        asset_value: 1,
        stable_value_gross: 1,
        stable_value_net: 1,
        deposit_timestamp: 1,
        deposit_fee_amount: 1,
        haircut_amount: 1,
        haircut_amount_asset_value: 1,
        withdraw_fee_amount: 1,
        insurance_fee_amount: 1,
        fees: FeeStruct {
            deposit_fee: 1,
            hair_cut: 1,
            withdraw_fee: 1,
            insurance_fee: 1,
            duration: 1,
            yield_duration: 1,
        },
        additional_buffer: Bytes::new(&env),
        is_disabled: false,
    };

    let token_id: u32 = client.mint(&admin, &user1, &yld_metadata);

    let stored_yld_metadata: YLDMetadata = client.get_nft_data(&token_id).unwrap();
    assert_eq!(
        stored_yld_metadata.uri,
        String::from_str(&env, "base_uri/1")
    );
    client.disable_nft(&admin, &token_id);

    client.transfer_from(&admin, &user1, &admin, &token_id);
}

#[test]
fn test_burn_feature() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = addr(&env, ADMIN);
    let user1 = addr(&env, USER1);

    let base_uri: String = String::from_str(&env, "base_uri");
    let contract_id = env.register(YldToken, (admin.clone(), base_uri));
    let client = YldTokenClient::new(&env, &contract_id);

    // Grant MINTER role
    client.grant_role(&admin, &admin, &String::from_str(&env, MINTER_ROLE));

    // Mint tokens
    let yld_metadata: YLDMetadata = YLDMetadata {
        asset_id: 1,
        uri: String::from_str(&env, "uri"),
        asset_value: 1,
        stable_value_gross: 1,
        stable_value_net: 1,
        deposit_timestamp: 1,
        deposit_fee_amount: 1,
        haircut_amount: 1,
        haircut_amount_asset_value: 1,
        withdraw_fee_amount: 1,
        insurance_fee_amount: 1,
        fees: FeeStruct {
            deposit_fee: 1,
            hair_cut: 1,
            withdraw_fee: 1,
            insurance_fee: 1,
            duration: 1,
            yield_duration: 1,
        },
        additional_buffer: Bytes::new(&env),
        is_disabled: false,
    };

    let token_id: u32 = client.mint(&admin, &user1, &yld_metadata);

    client.disable_nft(&admin, &token_id);

    assert_eq!(client.try_burn(&admin, &user1, &token_id).is_err(), true);

    client.enable_nft(&admin, &token_id);
    assert_eq!(client.try_burn(&admin, &user1, &token_id).is_err(), true);
    client.approve(&user1, &admin, &token_id, &60);
    client.burn(&admin, &user1, &token_id);
}

#[test]
fn test_override_feature() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = addr(&env, ADMIN);
    let user1 = addr(&env, USER1);

    let base_uri: String = String::from_str(&env, "base_uri");
    let contract_id = env.register(YldToken, (admin.clone(), base_uri));
    let client = YldTokenClient::new(&env, &contract_id);

    // Grant MINTER role
    client.grant_role(&admin, &admin, &String::from_str(&env, MINTER_ROLE));

    // Mint tokens
    let yld_metadata: YLDMetadata = YLDMetadata {
        asset_id: 1,
        uri: String::from_str(&env, "uri"),
        asset_value: 1,
        stable_value_gross: 1,
        stable_value_net: 1,
        deposit_timestamp: 1,
        deposit_fee_amount: 1,
        haircut_amount: 1,
        haircut_amount_asset_value: 1,
        withdraw_fee_amount: 1,
        insurance_fee_amount: 1,
        fees: FeeStruct {
            deposit_fee: 1,
            hair_cut: 1,
            withdraw_fee: 1,
            insurance_fee: 1,
            duration: 1,
            yield_duration: 1,
        },
        additional_buffer: Bytes::new(&env),
        is_disabled: false,
    };

    let token_id: u32 = client.mint(&admin, &admin, &yld_metadata);
    assert_eq!(client.balance(&admin), 1);
    assert_eq!(client.balance(&user1), 0);

    client.transfer(&admin, &user1, &token_id);
    assert_eq!(client.balance(&admin), 0);
    assert_eq!(client.balance(&user1), 1);

    client.approve(&user1, &admin, &token_id, &60);
    client.transfer_from(&admin, &user1, &admin, &token_id);
    assert_eq!(client.balance(&admin), 1);
    assert_eq!(client.balance(&user1), 0);
}

#[test]
fn test_upgrade_call() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::from_str(&env, ADMIN);
    let unauthorized_user = Address::from_str(&env, USER1);

    let base_uri: String = String::from_str(&env, "base_uri");
    let contract_id = env.register(YldToken, (admin.clone(), base_uri));
    let client = YldTokenClient::new(&env, &contract_id);
    assert_eq!(client.version(), 1);

    const WASM: &[u8] = include_bytes!("../../../wasm32v1-none/release/yld_token.wasm");
    let new_wasm_hash = env.deployer().upload_contract_wasm(WASM);

    assert_eq!(
        client
            .try_upgrade(&unauthorized_user, &new_wasm_hash)
            .is_err(),
        true
    );
    client.upgrade(&admin, &new_wasm_hash);

    client.upgrade(&admin, &new_wasm_hash);
    assert_eq!(client.symbol(), String::from_str(&env, "YLD"));
    client.revoke_role(&admin, &admin, &String::from_str(&env, UPGRADER_ROLE));
    assert_eq!(client.try_upgrade(&admin, &new_wasm_hash).is_err(), true);
}
