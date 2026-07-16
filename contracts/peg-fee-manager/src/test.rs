#![cfg(test)]

use crate::{PegFeeManager, PegFeeManagerClient};
use soroban_sdk::{Address, Env, String};

pub const DEPLOYER: &str = "GABE6NH6YU2TQWQGKPHBQ52F5YTT5LZCML6OSK7FTE4Q2BXI3D4KGCLL";
pub const REGISTER: &str = "CCQSMLMMROOHOUOE3UG3ANVBMS3FAIIJE7H22SYESCDD57TDCNUX4DX2";
pub const UNAUTHORIZED_USER: &str = "GDFRU4RUDYDHREKKPVQ7YFQ7PB5RZC3I2K2NMHF4NXDVWGGFUGCNOIF5";

#[test]
fn test_constructor_and_access_control_init() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::from_str(&env, DEPLOYER);
    let register = Address::from_str(&env, REGISTER);

    let contract_id = env.register(PegFeeManager, (admin.clone(), register.clone()));
    let client = PegFeeManagerClient::new(&env, &contract_id);

    assert_eq!(client.fetch_register(), register);
    assert!(client.has_role(&admin, &String::from_str(&env, "DEFAULT_ADMIN_ROLE")));
}

#[test]
fn test_update_fees_rejects_unauthorized_caller() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::from_str(&env, DEPLOYER);
    let register = Address::from_str(&env, REGISTER);
    let unauthorized = Address::from_str(&env, UNAUTHORIZED_USER);

    let contract_id = env.register(PegFeeManager, (admin.clone(), register.clone()));
    let client = PegFeeManagerClient::new(&env, &contract_id);

    assert!(client
        .try_update_fees(&unauthorized, &100u128, &100u128)
        .is_err());
}

#[test]
fn test_update_fees_rejects_fee_percentage_over_constant() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::from_str(&env, DEPLOYER);
    let register = Address::from_str(&env, REGISTER);

    let contract_id = env.register(PegFeeManager, (admin.clone(), register.clone()));
    let client = PegFeeManagerClient::new(&env, &contract_id);

    // FEES_CONSTANT is 10^9; 2 * 10^9 must be rejected before any
    // cross-contract call into the (here, dummy) register address is made.
    assert!(client
        .try_update_fees(&admin, &2_000_000_000u128, &0u128)
        .is_err());
}
