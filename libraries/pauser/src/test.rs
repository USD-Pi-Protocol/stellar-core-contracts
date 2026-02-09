#![cfg(test)]

use crate::test_contract::{Dummy, DummyClient};
use soroban_sdk::{self, Address, Env};

#[test]
fn test_init_pauser() {
    let env = Env::default();
    env.mock_all_auths();
    let contract_id = env.register(Dummy, ());
    let client = DummyClient::new(&env, &contract_id);

    assert!(client.is_paused() == false);
}

#[test]
#[should_panic(expected = "Error(Contract, #51)]")]
fn test_init_pauser_twice() {
    let env = Env::default();
    env.mock_all_auths();
    let contract_id = env.register(Dummy, ());
    let client = DummyClient::new(&env, &contract_id);

    assert!(client.is_paused() == false);
    client.call_init();
}

#[test]
fn test_pause_unpause() {
    let env = Env::default();
    env.mock_all_auths();
    let user1 = Address::from_str(
        &env,
        "GABE6NH6YU2TQWQGKPHBQ52F5YTT5LZCML6OSK7FTE4Q2BXI3D4KGCLL",
    );
    let contract_id = env.register(Dummy, ());
    let client = DummyClient::new(&env, &contract_id);

    assert_eq!(client.is_paused(), false);

    client.pause(&user1);
    assert_eq!(client.is_paused(), true);

    client.unpause(&user1);
    assert_eq!(client.is_paused(), false);
}

#[test]
#[should_panic(expected = "Error(Contract, #52)]")]
fn test_invalid_pause() {
    let env = Env::default();
    env.mock_all_auths();
    let user1 = Address::from_str(
        &env,
        "GABE6NH6YU2TQWQGKPHBQ52F5YTT5LZCML6OSK7FTE4Q2BXI3D4KGCLL",
    );
    let contract_id = env.register(Dummy, ());
    let client = DummyClient::new(&env, &contract_id);

    assert_eq!(client.is_paused(), false);

    client.pause(&user1);
    assert_eq!(client.is_paused(), true);

    client.pause(&user1);
}

#[test]
#[should_panic(expected = "Error(Contract, #53)]")]
fn test_invalid_unpause() {
    let env = Env::default();
    env.mock_all_auths();
    let user1 = Address::from_str(
        &env,
        "GABE6NH6YU2TQWQGKPHBQ52F5YTT5LZCML6OSK7FTE4Q2BXI3D4KGCLL",
    );
    let contract_id = env.register(Dummy, ());
    let client = DummyClient::new(&env, &contract_id);

    assert_eq!(client.is_paused(), false);

    client.unpause(&user1);
}

#[test]
#[should_panic(expected = "Error(Contract, #52)]")]
fn test_modifiers() {
    let env = Env::default();
    env.mock_all_auths();
    let user1 = Address::from_str(
        &env,
        "GABE6NH6YU2TQWQGKPHBQ52F5YTT5LZCML6OSK7FTE4Q2BXI3D4KGCLL",
    );
    let contract_id = env.register(Dummy, ());
    let client = DummyClient::new(&env, &contract_id);

    assert_eq!(client.is_paused(), false);
    client.when_not_paused();

    client.pause(&user1);
    assert_eq!(client.is_paused(), true);
    client.when_not_paused();
}

#[test]
#[should_panic(expected = "Error(Contract, #52)]")]
fn test_invalid_when_not_paused() {
    let env = Env::default();
    env.mock_all_auths();
    let user1 = Address::from_str(
        &env,
        "GABE6NH6YU2TQWQGKPHBQ52F5YTT5LZCML6OSK7FTE4Q2BXI3D4KGCLL",
    );
    let contract_id = env.register(Dummy, ());
    let client = DummyClient::new(&env, &contract_id);

    assert_eq!(client.is_paused(), false);
    client.pause(&user1);
    client.when_not_paused();
}

#[test]
#[should_panic(expected = "Error(Contract, #53)]")]
fn test_invalid_when_paused() {
    let env = Env::default();
    env.mock_all_auths();
    let contract_id = env.register(Dummy, ());
    let client = DummyClient::new(&env, &contract_id);

    assert_eq!(client.is_paused(), false);
    client.when_paused();
}
