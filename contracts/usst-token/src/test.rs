#![cfg(test)]

use crate::{UsstToken, UsstTokenClient, BRIDGE_ROLE, LIST_MANAGER_ROLE, MINTER_ROLE, PAUSE_ROLE};
use soroban_sdk::{Address, Bytes, Env, String};
use stbl_core_types::UPGRADER_ROLE;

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

    let contract_id = env.register(UsstToken, (admin.clone(), None::<u32>));
    let client = UsstTokenClient::new(&env, &contract_id);

    assert_eq!(client.decimals(), 18);
    assert_eq!(
        client.name(),
        String::from_str(&env, "STBL_USST - USST Token")
    );
    assert_eq!(client.symbol(), String::from_str(&env, "USST"));
}

#[test]
fn test_grant_roles_and_mint() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = addr(&env, ADMIN);
    let user1 = addr(&env, USER1);

    let contract_id = env.register(UsstToken, (admin.clone(), None::<u32>));
    let client = UsstTokenClient::new(&env, &contract_id);

    // Grant MINTER role
    client.grant_role(&admin, &admin, &String::from_str(&env, MINTER_ROLE));

    // Mint 1000 tokens
    client.mint(&admin, &user1, &1000u128);

    assert_eq!(client.balance(&user1) as u128, 1000);
}

#[test]
#[should_panic(expected = "Error(Contract, #300)]")]
fn test_mint_exceeds_cap_panics() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = addr(&env, ADMIN);
    let user1 = addr(&env, USER1);

    let contract_id = env.register(UsstToken, (admin.clone(), None::<u32>));
    let client = UsstTokenClient::new(&env, &contract_id);

    client.grant_role(&admin, &admin, &String::from_str(&env, MINTER_ROLE));

    // Try minting above max cap
    client.mint(&admin, &user1, &(super::MAX_CAP + 1));
}

#[test]
#[should_panic(expected = "Error(Contract, #2)]")]
fn test_mint_without_role_panics() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = addr(&env, ADMIN);
    let user1 = addr(&env, USER1);

    let contract_id = env.register(UsstToken, (admin.clone(), None::<u32>));
    let client = UsstTokenClient::new(&env, &contract_id);

    // No minter role assigned → should panic
    client.mint(&admin, &user1, &100);
}

#[test]
fn test_bridge_mint_and_burn() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = addr(&env, ADMIN);
    let user1 = addr(&env, USER1);

    let contract_id = env.register(UsstToken, (admin.clone(), None::<u32>));
    let client = UsstTokenClient::new(&env, &contract_id);

    // Grant BRIDGE_ROLE
    client.grant_role(&admin, &admin, &String::from_str(&env, BRIDGE_ROLE));

    let data = Bytes::from_slice(&env, &[1, 2, 3]);

    client.bridge_mint(&admin, &user1, &500u128, &data);

    assert_eq!(client.balance(&user1) as u128, 500);

    client.approve(&user1, &admin, &200i128, &60);
    client.bridge_burn(&admin, &user1, &200u128, &data);

    assert_eq!(client.balance(&user1) as u128, 300);
}

#[test]
#[should_panic(expected = "Error(Contract, #2)]")]
fn test_bridge_mint_without_access() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = addr(&env, ADMIN);
    let user1 = addr(&env, USER1);

    let contract_id = env.register(UsstToken, (admin.clone(), None::<u32>));
    let client = UsstTokenClient::new(&env, &contract_id);

    // Mint some tokens
    let data = Bytes::from_slice(&env, &[9, 9, 9]);
    client.bridge_mint(&admin, &user1, &600u128, &data);
}

#[test]
#[should_panic(expected = "Error(Contract, #2)]")]
fn test_pause_and_unpause() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = addr(&env, ADMIN);
    let _user1 = addr(&env, USER1);

    let contract_id = env.register(UsstToken, (admin.clone(), None::<u32>));
    let client = UsstTokenClient::new(&env, &contract_id);

    // Grant required roles
    client.grant_role(&admin, &admin, &String::from_str(&env, PAUSE_ROLE));
    client.grant_role(&admin, &admin, &String::from_str(&env, MINTER_ROLE));

    // Pause
    client.pause(&admin);
    assert!(client.is_paused());

    // Unpause
    client.unpause(&admin);
    assert!(!client.is_paused());

    client.revoke_role(&admin, &admin, &String::from_str(&env, PAUSE_ROLE));
    client.unpause(&admin);
}

#[test]
#[should_panic(expected = "Error(Contract, #2)]")]
fn test_pause_without_role_panics() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = addr(&env, ADMIN);

    let contract_id = env.register(UsstToken, (admin.clone(), None::<u32>));
    let client = UsstTokenClient::new(&env, &contract_id);

    client.pause(&admin); // should panic because PAUSE_ROLE missing
}

#[test]
#[should_panic(expected = "Error(Contract, #2)]")]
fn test_blacklisted_without_access() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = addr(&env, ADMIN);

    let contract_id = env.register(UsstToken, (admin.clone(), None::<u32>));
    let client = UsstTokenClient::new(&env, &contract_id);

    assert_eq!(client.is_blacklisted(&admin), false);
    // Grant required roles
    client.grant_role(&admin, &admin, &String::from_str(&env, LIST_MANAGER_ROLE));

    client.enable_blacklist(&admin, &admin);
    assert_eq!(client.is_blacklisted(&admin), true);

    client.disable_blacklist(&admin, &admin);
    assert_eq!(client.is_blacklisted(&admin), false);

    client.revoke_role(&admin, &admin, &String::from_str(&env, LIST_MANAGER_ROLE));
    client.enable_blacklist(&admin, &admin);
}

#[test]
#[should_panic(expected = "Error(Contract, #302)]")]
fn test_already_blacklisted() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = addr(&env, ADMIN);

    let contract_id = env.register(UsstToken, (admin.clone(), None::<u32>));
    let client = UsstTokenClient::new(&env, &contract_id);

    assert_eq!(client.is_blacklisted(&admin), false);
    // Grant required roles
    client.grant_role(&admin, &admin, &String::from_str(&env, LIST_MANAGER_ROLE));

    client.enable_blacklist(&admin, &admin);
    assert_eq!(client.is_blacklisted(&admin), true);

    client.enable_blacklist(&admin, &admin);
}

#[test]
#[should_panic(expected = "Error(Contract, #303)]")]
fn test_already_non_blacklisted() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = addr(&env, ADMIN);

    let contract_id = env.register(UsstToken, (admin.clone(), None::<u32>));
    let client = UsstTokenClient::new(&env, &contract_id);

    assert_eq!(client.is_blacklisted(&admin), false);
    // Grant required roles
    client.grant_role(&admin, &admin, &String::from_str(&env, LIST_MANAGER_ROLE));

    client.disable_blacklist(&admin, &admin);
}

#[test]
fn test_blacklist_effect_on_transfers() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = addr(&env, ADMIN);
    let user1 = addr(&env, USER1);

    let contract_id = env.register(UsstToken, (admin.clone(), None::<u32>));
    let client = UsstTokenClient::new(&env, &contract_id);

    assert_eq!(client.is_blacklisted(&admin), false);
    // Grant required roles
    client.grant_role(&admin, &admin, &String::from_str(&env, MINTER_ROLE));
    client.grant_role(&admin, &admin, &String::from_str(&env, LIST_MANAGER_ROLE));

    client.mint(&admin, &user1, &1000_000_000_000_000_000u128);
    assert_eq!(client.balance(&user1), 1000_000_000_000_000_000i128);

    client.enable_blacklist(&admin, &user1);

    assert_eq!(
        client
            .try_mint(&admin, &user1, &1000_000_000_000_000_000u128)
            .is_err(),
        true
    );

    assert_eq!(
        client
            .try_burn(&user1, &250_000_000_000_000_000i128)
            .is_err(),
        true
    );
    assert_eq!(
        client
            .try_approve(&user1, &user1, &250_000_000_000_000_000i128, &60)
            .is_err(),
        true
    );
    assert_eq!(
        client
            .try_burn_from(&user1, &user1, &250_000_000_000_000_000i128)
            .is_err(),
        true
    );
    assert_eq!(client.balance(&user1), 1000_000_000_000_000_000i128);

    assert_eq!(
        client
            .try_bridge_mint(
                &admin,
                &user1,
                &250_000_000_000_000_000u128,
                &Bytes::new(&env)
            )
            .is_err(),
        true
    );
    assert_eq!(
        client
            .try_bridge_burn(
                &admin,
                &user1,
                &250_000_000_000_000_000u128,
                &Bytes::new(&env)
            )
            .is_err(),
        true
    );

    assert_eq!(
        client
            .try_transfer(&user1, &admin, &250_000_000_000_000_000i128)
            .is_err(),
        true
    );
    assert_eq!(
        client
            .try_transfer_from(&user1, &user1, &admin, &250_000_000_000_000_000i128)
            .is_err(),
        true
    );
}

#[test]
fn test_upgrade_call() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::from_str(&env, ADMIN);
    let unauthorized_user = Address::from_str(&env, USER1);

    let contract_id = env.register(UsstToken, (admin.clone(), None::<u32>));
    let client = UsstTokenClient::new(&env, &contract_id);
    assert_eq!(client.version(), 1);

    const WASM: &[u8] = include_bytes!("../../../wasm32v1-none/release/usst_token.wasm");
    let new_wasm_hash = env.deployer().upload_contract_wasm(WASM);

    assert_eq!(
        client
            .try_upgrade(&unauthorized_user, &new_wasm_hash)
            .is_err(),
        true
    );
    client.upgrade(&admin, &new_wasm_hash);

    client.upgrade(&admin, &new_wasm_hash);
    assert_eq!(client.symbol(), String::from_str(&env, "USST"));
    client.revoke_role(&admin, &admin, &String::from_str(&env, UPGRADER_ROLE));
    assert_eq!(client.try_upgrade(&admin, &new_wasm_hash).is_err(), true);
}
