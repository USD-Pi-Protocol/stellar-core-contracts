#![no_std]
use soroban_sdk::{contract, contractimpl, contracttype, Address, BytesN, Env, String, U256};
use stbl_core_types::{utils::touch_persistent, DEFAULT_ADMIN_ROLE, UPGRADER_ROLE};

use crate::events::{
    ContractUpgradedEvent, OracleDisabledEvent, OracleEnabledEvent, OracleSetDecimalsEvent,
    OracleSetPriceThresholdEvent,
};
use access_control::{impl_access_control_for, AccessControl};
use stbl_core_interfaces::oracle::{ExternalOracleClient, OracleTrait};

pub mod events;
pub mod utils;

/// Internal storage keys
#[derive(Clone)]
#[contracttype]
pub enum DataKey {
    RwaOracle,
    PriceDecimals,
    PriceThreshold,
    Enabled,
}

// ---------- small helpers for storage ----------

fn is_enabled(env: &Env) -> bool {
    let key = DataKey::Enabled;
    match env.storage().persistent().get(&key) {
        Some(value) => {
            touch_persistent(&env, &key);
            value
        }
        None => false,
    }
}

fn get_rwa_oracle(env: &Env) -> Address {
    let key = DataKey::RwaOracle;
    touch_persistent(&env, &key);
    env.storage().persistent().get(&key).unwrap()
}

fn get_price_decimals(env: &Env) -> u32 {
    let key = DataKey::PriceDecimals;
    touch_persistent(&env, &key);
    env.storage().persistent().get(&key).unwrap()
}

fn get_price_threshold(env: &Env) -> u64 {
    let key = DataKey::PriceThreshold;
    touch_persistent(&env, &key);
    env.storage().persistent().get(&key).unwrap()
}

fn update_flag(env: &Env, flag: bool) {
    let key = DataKey::Enabled;
    env.storage().persistent().set(&key, &flag);
    touch_persistent(&env, &key);
}

fn set_rwa_oracle(env: &Env, rwa_oracle: &Address) {
    let key = DataKey::RwaOracle;
    env.storage().persistent().set(&key, rwa_oracle);
    touch_persistent(&env, &key);
}

fn set_price_decimals(env: &Env, decimals: &u32) {
    let key = DataKey::PriceDecimals;
    env.storage().persistent().set(&key, decimals);
    touch_persistent(&env, &key);
}

fn set_price_threshold(env: &Env, threshold: &u64) {
    let key = DataKey::PriceThreshold;
    env.storage().persistent().set(&key, threshold);
    touch_persistent(&env, &key);
}

// ----------------- main contract -----------------

#[contract]
pub struct AssetOracle;

#[contractimpl]
impl AssetOracle {
    pub fn __constructor(
        env: Env,
        caller: Address,
        rwa_oracle: Address,
        price_decimals: u32,
        price_threshold: u64,
    ) {
        caller.require_auth();
        AccessControl::init_access_control(&env, &caller);
        AccessControl::grant_role(
            &env,
            &caller,
            &caller,
            &String::from_str(&env, UPGRADER_ROLE),
        );

        update_flag(&env, true);
        set_rwa_oracle(&env, &rwa_oracle);
        set_price_decimals(&env, &price_decimals);
        set_price_threshold(&env, &price_threshold);
    }

    /// Explicit upgrade, using registry’s AccessControl for UPGRADER_ROLE
    pub fn upgrade(env: Env, caller: Address, new_wasm_hash: BytesN<32>) {
        caller.require_auth();
        let role = String::from_str(&env, UPGRADER_ROLE);
        if !AccessControl::has_role(&env, &caller, &role) {
            panic!("STBL_UnauthorizedCaller");
        }

        env.deployer()
            .update_current_contract_wasm(new_wasm_hash.clone());

        env.events().publish_event(&ContractUpgradedEvent {
            new_impl: new_wasm_hash,
        });
    }
}

#[contractimpl]
impl OracleTrait for AssetOracle {
    fn version(_env: Env) -> u64 {
        1
    }

    fn is_enabled(env: Env) -> bool {
        is_enabled(&env)
    }

    fn enable_oracle(env: Env, caller: Address) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, DEFAULT_ADMIN_ROLE));

        assert_eq!(is_enabled(&env), false, "Oracle is already enabled");
        update_flag(&env, true);
        env.events().publish_event(&OracleEnabledEvent {});
    }

    fn disable_oracle(env: Env, caller: Address) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, DEFAULT_ADMIN_ROLE));

        assert_eq!(is_enabled(&env), true, "Oracle is already disabled");
        update_flag(&env, false);
        env.events().publish_event(&OracleDisabledEvent {});
    }

    fn set_price_decimals(env: Env, caller: Address, decimals: u32) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, DEFAULT_ADMIN_ROLE));

        set_price_decimals(&env, &decimals);
        env.events()
            .publish_event(&OracleSetDecimalsEvent { decimals });
    }

    fn set_price_threshold(env: Env, caller: Address, threshold: u64) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, DEFAULT_ADMIN_ROLE));

        set_price_threshold(&env, &threshold);
        env.events()
            .publish_event(&OracleSetPriceThresholdEvent { threshold });
    }

    fn get_price_decimals(env: Env) -> u32 {
        get_price_decimals(&env)
    }

    fn fetch_price_threshold(env: Env) -> u64 {
        get_price_threshold(&env)
    }

    fn fetch_price(env: Env) -> u128 {
        if !is_enabled(&env) {
            panic!("OracleError::OracleDisabled");
            // panic_with_error!(env, OracleError::OracleDisabled);
        }
        // Load external oracle
        let rwa_addr = get_rwa_oracle(&env);
        let rwa = ExternalOracleClient::new(&env, &rwa_addr);

        let (price, timestamp) = rwa.get_price_data();

        let threshold = get_price_threshold(&env);
        let now = env.ledger().timestamp();

        // Stale price check
        if timestamp + threshold <= now {
            panic!("OracleError::OracleStalePrice");
            // panic_with_error!(env, OracleError::OracleStalePrice);
        }

        price
    }

    fn fetch_forward_price(env: Env, asset_amount: u128) -> u128 {
        let price_decimals = get_price_decimals(&env);
        let current_price = AssetOracle::fetch_price(env.clone());

        let asset_value_with_decimals =
            U256::from_u128(&env, current_price).mul(&U256::from_u128(&env, asset_amount));
        let value =
            asset_value_with_decimals.div(&U256::from_u128(&env, u128::pow(10, price_decimals)));
        value.to_u128().unwrap()
    }

    fn fetch_inverse_price(env: Env, asset_value: u128) -> u128 {
        let price_decimals = get_price_decimals(&env);
        let current_price = AssetOracle::fetch_price(env.clone());

        let asset_value_with_decimals = U256::from_u128(&env, asset_value)
            .mul(&U256::from_u128(&env, u128::pow(10, price_decimals)));
        let value = asset_value_with_decimals.div(&U256::from_u128(&env, current_price));
        value.to_u128().unwrap()
    }
}

impl_access_control_for!(AssetOracle);

#[cfg(feature = "test-contract")]
mod test;
