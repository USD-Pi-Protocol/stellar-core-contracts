#![cfg(test)]

use crate::test_contract::{Dummy, DummyClient};
use soroban_sdk::{self, Address, Env, String};

#[test]
fn test_init_access_control() {
    let env = Env::default();
    env.mock_all_auths();

    let user1 = Address::from_str(
        &env,
        "GABE6NH6YU2TQWQGKPHBQ52F5YTT5LZCML6OSK7FTE4Q2BXI3D4KGCLL",
    );
    let contract_id = env.register(Dummy, (user1.clone(),));
    let client = DummyClient::new(&env, &contract_id);

    let default_admin_role: String = soroban_sdk::String::from_str(&env, "DEFAULT_ADMIN_ROLE");
    assert!(client.has_role(&user1, &default_admin_role));

    let default_admin_role: String = soroban_sdk::String::from_str(&env, "DEFAULT_ADMIN_ROLE1");
    assert_eq!(client.has_role(&user1, &default_admin_role), false);
}

#[test]
#[should_panic(expected = "Error(Contract, #1)]")]
fn test_init_access_control_twice() {
    let env = Env::default();
    env.mock_all_auths();

    let user1 = Address::from_str(
        &env,
        "GABE6NH6YU2TQWQGKPHBQ52F5YTT5LZCML6OSK7FTE4Q2BXI3D4KGCLL",
    );
    let contract_id = env.register(Dummy, (user1.clone(),));
    let client = DummyClient::new(&env, &contract_id);

    client.call_init(&user1);
}

#[test]
#[should_panic(expected = "Error(Contract, #2)]")]
fn test_invalid_grant_role() {
    let env = Env::default();
    env.mock_all_auths();
    let user1 = Address::from_str(
        &env,
        "GABE6NH6YU2TQWQGKPHBQ52F5YTT5LZCML6OSK7FTE4Q2BXI3D4KGCLL",
    );
    let contract_id = env.register(Dummy, (user1.clone(),));
    let client = DummyClient::new(&env, &contract_id);

    let default_admin_role: String = soroban_sdk::String::from_str(&env, "DEFAULT_ADMIN_ROLE");
    let user2 = Address::from_str(
        &env,
        "GAIH3ULLFQ4DGSECF2AR555KZ4KNDGEKN4AFI4SU2M7B43MGK3QJZNSR",
    );
    client.grant_role(&user2, &user2, &default_admin_role);
}

#[test]
#[should_panic(expected = "Error(Contract, #2)]")]
fn test_invalid_setup_role() {
    let env = Env::default();
    env.mock_all_auths();
    let user1 = Address::from_str(
        &env,
        "GABE6NH6YU2TQWQGKPHBQ52F5YTT5LZCML6OSK7FTE4Q2BXI3D4KGCLL",
    );
    let contract_id = env.register(Dummy, (user1.clone(),));
    let client = DummyClient::new(&env, &contract_id);

    let default_admin_role: String = soroban_sdk::String::from_str(&env, "DEFAULT_ADMIN_ROLE");
    let user2 = Address::from_str(
        &env,
        "GAIH3ULLFQ4DGSECF2AR555KZ4KNDGEKN4AFI4SU2M7B43MGK3QJZNSR",
    );
    client.update_role_admin(&user2, &default_admin_role, &default_admin_role);
}

#[test]
#[should_panic(expected = "Error(Contract, #2)]")]
fn test_invalid_setup_role_2() {
    let env = Env::default();
    env.mock_all_auths();
    let user1 = Address::from_str(
        &env,
        "GABE6NH6YU2TQWQGKPHBQ52F5YTT5LZCML6OSK7FTE4Q2BXI3D4KGCLL",
    );
    let contract_id = env.register(Dummy, (user1.clone(),));
    let client = DummyClient::new(&env, &contract_id);

    let default_admin_role: String = soroban_sdk::String::from_str(&env, "DEFAULT_ADMIN_ROLE");
    let minter_role: String = soroban_sdk::String::from_str(&env, "MINTER_ROLE");
    assert_eq!(
        client.get_role_admin(&default_admin_role),
        default_admin_role
    );

    client.update_role_admin(&user1, &default_admin_role, &minter_role);
    assert_eq!(client.get_role_admin(&default_admin_role), minter_role);

    client.update_role_admin(&user1, &default_admin_role, &default_admin_role);
}

#[test]
fn test_renounce_role_access() {
    let env = Env::default();
    env.mock_all_auths();
    let user1 = Address::from_str(
        &env,
        "GABE6NH6YU2TQWQGKPHBQ52F5YTT5LZCML6OSK7FTE4Q2BXI3D4KGCLL",
    );
    let contract_id = env.register(Dummy, (user1.clone(),));
    let client = DummyClient::new(&env, &contract_id);

    let default_admin_role: String = soroban_sdk::String::from_str(&env, "DEFAULT_ADMIN_ROLE");
    let minter_role: String = soroban_sdk::String::from_str(&env, "MINTER_ROLE");

    client.grant_role(&user1, &user1, &minter_role);

    assert_eq!(client.has_role(&user1, &default_admin_role), true);
    assert_eq!(client.has_role(&user1, &minter_role), true);

    client.renounce_role(&user1, &user1, &minter_role);
    client.renounce_role(&user1, &user1, &default_admin_role);

    assert_eq!(client.has_role(&user1, &default_admin_role), false);
    assert_eq!(client.has_role(&user1, &minter_role), false);
}

#[test]
#[should_panic(expected = "Error(Contract, #2)]")]
fn test_invalid_renounce_role_access() {
    let env = Env::default();
    env.mock_all_auths();
    let user1 = Address::from_str(
        &env,
        "GABE6NH6YU2TQWQGKPHBQ52F5YTT5LZCML6OSK7FTE4Q2BXI3D4KGCLL",
    );
    let contract_id = env.register(Dummy, (user1.clone(),));
    let client = DummyClient::new(&env, &contract_id);

    let minter_role: String = soroban_sdk::String::from_str(&env, "MINTER_ROLE");

    client.renounce_role(&user1, &user1, &minter_role);
}

#[test]
#[should_panic(expected = "assertion `left == right` failed")]
fn test_invalid_renounce_role_access_2() {
    let env = Env::default();
    env.mock_all_auths();
    let user1 = Address::from_str(
        &env,
        "GABE6NH6YU2TQWQGKPHBQ52F5YTT5LZCML6OSK7FTE4Q2BXI3D4KGCLL",
    );
    let user2 = Address::from_str(
        &env,
        "GAIH3ULLFQ4DGSECF2AR555KZ4KNDGEKN4AFI4SU2M7B43MGK3QJZNSR",
    );
    let contract_id = env.register(Dummy, (user1.clone(),));
    let client = DummyClient::new(&env, &contract_id);

    let minter_role: String = soroban_sdk::String::from_str(&env, "MINTER_ROLE");

    client.renounce_role(&user1, &user2, &minter_role);
}

#[test]
fn test_invoke_role_access() {
    let env = Env::default();
    env.mock_all_auths();
    let user1 = Address::from_str(
        &env,
        "GABE6NH6YU2TQWQGKPHBQ52F5YTT5LZCML6OSK7FTE4Q2BXI3D4KGCLL",
    );
    let user2 = Address::from_str(
        &env,
        "GAIH3ULLFQ4DGSECF2AR555KZ4KNDGEKN4AFI4SU2M7B43MGK3QJZNSR",
    );
    let contract_id = env.register(Dummy, (user1.clone(),));
    let client = DummyClient::new(&env, &contract_id);

    let minter_role: String = soroban_sdk::String::from_str(&env, "MINTER_ROLE");
    assert_eq!(client.has_role(&user2, &minter_role), false);
    client.grant_role(&user1, &user2, &minter_role);

    assert_eq!(client.has_role(&user2, &minter_role), true);

    client.revoke_role(&user1, &user2, &minter_role);

    assert_eq!(client.has_role(&user2, &minter_role), false);
}
