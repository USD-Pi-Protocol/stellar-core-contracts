#![cfg(test)]
use soroban_sdk::{
    testutils::{Ledger, LedgerInfo},
    Address, Env,
};
use stbl_core_interfaces::yield_distributor::YieldDistributorClient;

use crate::AssetYieldDistributor;

pub const DEPLOYER: &str = "GABE6NH6YU2TQWQGKPHBQ52F5YTT5LZCML6OSK7FTE4Q2BXI3D4KGCLL";
pub const ASSET_ID: u64 = 5;
pub const REGISTRY: &str = "CCQSMLMMROOHOUOE3UG3ANVBMS3FAIIJE7H22SYESCDD57TDCNUX4DX2";

#[test]
fn test_constructor() {
    let env = Env::default();
    env.mock_all_auths();

    // Prepare admin and token addresses
    let deployer = Address::from_str(&env, DEPLOYER);
    let registry = Address::from_str(&env, REGISTRY);

    env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + 1000 as u32,
        timestamp: env.ledger().timestamp() + 5000,
        ..env.ledger().get()
    });
    let contract_id = env.register(
        AssetYieldDistributor,
        (deployer.clone(), registry.clone(), ASSET_ID),
    );
    let client = YieldDistributorClient::new(&env, &contract_id);

    assert_eq!(client.version(), 1u64);
    assert_eq!(client.fetch_registry(), registry);
    assert_eq!(client.fetch_asset_id(), ASSET_ID);
    assert_eq!(
        client.fetch_previous_distribution(),
        env.ledger().timestamp()
    );
    assert_eq!(client.fetch_total_supply(), 0);
    assert_eq!(client.fetch_reward_index(), 0);
}

#[test]
#[should_panic]
fn test_invalid_call() {
    let env = Env::default();
    env.mock_all_auths();

    let deployer = Address::from_str(&env, DEPLOYER);
    let registry = Address::from_str(&env, REGISTRY);

    env.ledger().set(LedgerInfo {
        sequence_number: env.ledger().sequence() + 1000 as u32,
        timestamp: env.ledger().timestamp() + 5000,
        ..env.ledger().get()
    });
    let contract_id = env.register(
        AssetYieldDistributor,
        (deployer.clone(), registry.clone(), ASSET_ID),
    );
    let client = YieldDistributorClient::new(&env, &contract_id);

    client.claim(&deployer, &ASSET_ID);
}
