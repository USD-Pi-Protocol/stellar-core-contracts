#![no_std]

use sep_40_oracle::{Asset, PriceFeedClient};
use soroban_sdk::{
    contract, contractimpl, contracttype, panic_with_error, Address, BytesN, Env, String, Vec, U256,
};
use stbl_core_types::{utils::touch_instance, DEFAULT_ADMIN_ROLE, UPGRADER_ROLE};

use crate::{
    errors::CustomContractError,
    events::{
        ContractUpgradedEvent, OracleDisabledEvent, OracleEnabledEvent, OracleSetDecimalsEvent,
        OracleSetPriceThresholdEvent,
    },
};
use access_control::{impl_access_control_for, AccessControl};
use stbl_core_interfaces::oracle::OracleTrait;

pub(crate) mod errors;
pub mod events;
pub mod utils;

#[contracttype]
#[derive(Clone)]
pub struct OracleCache {
    pub price: u128,
    pub price_decimals: u32,
    pub expires_at: u32,
}

/// Internal storage keys
#[derive(Clone)]
#[contracttype]
pub enum DataKey {
    Cache,
    RwaOracle,
    PriceDecimals,
    PriceThreshold,
    Enabled,
    Asset,
}

fn get_cache(env: &Env) -> Option<OracleCache> {
    let key = DataKey::Cache;
    match env.storage().temporary().get::<DataKey, OracleCache>(&key) {
        Some(value) => {
            if env.ledger().sequence() == value.expires_at {
                return Some(value);
            }
            None
        }
        None => None,
    }
}

fn set_cache(env: &Env, price: u128, price_decimals: u32) {
    let key = DataKey::Cache;
    env.storage().temporary().set(
        &key,
        &OracleCache {
            expires_at: env.ledger().sequence(),
            price,
            price_decimals,
        },
    );
}

fn delete_cache(env: &Env) {
    let key = DataKey::Cache;
    env.storage().temporary().remove(&key);
}

// ---------- small helpers for storage ----------

fn is_enabled(env: &Env) -> bool {
    let key = DataKey::Enabled;
    match env.storage().instance().get(&key) {
        Some(value) => {
            touch_instance(&env);
            value
        }
        None => false,
    }
}

fn get_rwa_oracle(env: &Env) -> Address {
    let key = DataKey::RwaOracle;
    touch_instance(&env);
    env.storage().instance().get(&key).unwrap()
}

fn get_asset_address(env: &Env) -> Address {
    let key = DataKey::Asset;
    touch_instance(&env);
    env.storage().instance().get(&key).unwrap()
}

fn get_price_decimals(env: &Env) -> u32 {
    let key = DataKey::PriceDecimals;
    touch_instance(&env);
    env.storage().instance().get(&key).unwrap()
}

fn get_price_threshold(env: &Env) -> u64 {
    let key = DataKey::PriceThreshold;
    touch_instance(&env);
    env.storage().instance().get(&key).unwrap()
}

fn update_flag(env: &Env, flag: bool) {
    let key = DataKey::Enabled;
    env.storage().instance().set(&key, &flag);
    delete_cache(&env);
    touch_instance(&env);
}

fn set_rwa_oracle(env: &Env, rwa_oracle: &Address) {
    let key = DataKey::RwaOracle;
    env.storage().instance().set(&key, rwa_oracle);
    delete_cache(&env);
    touch_instance(&env);
}

fn set_price_decimals(env: &Env, decimals: &u32) {
    let key = DataKey::PriceDecimals;
    env.storage().instance().set(&key, decimals);
    delete_cache(&env);
    touch_instance(&env);
}

fn set_price_threshold(env: &Env, threshold: &u64) {
    let key = DataKey::PriceThreshold;
    env.storage().instance().set(&key, threshold);
    delete_cache(&env);
    touch_instance(&env);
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
        AccessControl::_grant_role(&env, &caller, &String::from_str(&env, UPGRADER_ROLE));

        if price_decimals > 18 {
            panic_with_error!(&env, CustomContractError::OracleInvalidDecimals);
        }
        if price_threshold == 0 {
            panic_with_error!(&env, CustomContractError::OracleInvalidThreshold);
        }

        let rwa = PriceFeedClient::new(&env, &rwa_oracle);
        let rwa_oracle_decimals: u32 = rwa.decimals();
        assert_eq!(price_decimals, rwa_oracle_decimals);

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
            panic_with_error!(&env, CustomContractError::UnauthorizedCaller);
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

    fn setup_asset(env: Env, caller: Address, asset_addr: Address) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, DEFAULT_ADMIN_ROLE));

        let key = DataKey::Asset;
        env.storage().instance().set(&key, &asset_addr);

        let rwa_addr = get_rwa_oracle(&env);
        let rwa = PriceFeedClient::new(&env, &rwa_addr);

        let asset_addr: Address = get_asset_address(&env);
        assert_eq!(rwa.lastprice(&Asset::Stellar(asset_addr)).is_some(), true);
        env.events().publish_event(&OracleEnabledEvent {});
    }

    fn is_enabled(env: Env) -> bool {
        is_enabled(&env)
    }

    fn enable_oracle(env: Env, caller: Address) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, DEFAULT_ADMIN_ROLE));

        if is_enabled(&env) {
            panic_with_error!(&env, CustomContractError::OracleAlreadyEnabled);
        }
        update_flag(&env, true);
        env.events().publish_event(&OracleEnabledEvent {});
    }

    fn disable_oracle(env: Env, caller: Address) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, DEFAULT_ADMIN_ROLE));

        if !is_enabled(&env) {
            panic_with_error!(&env, CustomContractError::OracleAlreadyDisabled);
        }
        update_flag(&env, false);
        env.events().publish_event(&OracleDisabledEvent {});
    }

    fn set_price_decimals(env: Env, caller: Address, decimals: u32) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, DEFAULT_ADMIN_ROLE));

        if decimals > 18 {
            panic_with_error!(&env, CustomContractError::OracleInvalidDecimals);
        }
        let rwa_addr = get_rwa_oracle(&env);
        let rwa = PriceFeedClient::new(&env, &rwa_addr);
        let rwa_oracle_decimals: u32 = rwa.decimals();
        assert_eq!(decimals, rwa_oracle_decimals);

        set_price_decimals(&env, &decimals);
        env.events()
            .publish_event(&OracleSetDecimalsEvent { decimals });
    }

    fn set_price_threshold(env: Env, caller: Address, threshold: u64) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, DEFAULT_ADMIN_ROLE));

        if threshold == 0 {
            panic_with_error!(&env, CustomContractError::OracleInvalidThreshold);
        }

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

    fn get_rwa_oracle(env: Env) -> Address {
        get_rwa_oracle(&env)
    }

    fn fetch_price(env: Env) -> u128 {
        if !is_enabled(&env) {
            panic_with_error!(&env, CustomContractError::OracleDisabled);
        }
        // Load external oracle
        let rwa_addr = get_rwa_oracle(&env);
        let rwa = PriceFeedClient::new(&env, &rwa_addr);

        let asset_addr: Address = get_asset_address(&env);
        let (price, timestamp): (i128, u64) = match rwa.lastprice(&Asset::Stellar(asset_addr)) {
            None => panic_with_error!(&env, CustomContractError::PriceFeedUnavailable),
            Some(value) => (value.price, value.timestamp),
        };
        let price: u128 = if price > 0 {
            price as u128
        } else {
            panic_with_error!(&env, CustomContractError::OracleInvalidPrice);
        };

        let threshold = get_price_threshold(&env);
        let now = env.ledger().timestamp();

        // Reject future timestamps — a clock/config mistake or faulty
        // adapter should not silently extend a price's validity window.
        if timestamp > now {
            panic_with_error!(&env, CustomContractError::OracleFutureTimestamp);
        }
        // Stale price check
        if timestamp + threshold <= now {
            panic_with_error!(&env, CustomContractError::OracleStalePrice);
        }

        price
    }

    fn fetch_forward_price(env: Env, asset_amount: u128) -> u128 {
        let price_decimals: u32;
        let current_price: u128;
        match get_cache(&env) {
            Some(oracle_cache) => {
                current_price = oracle_cache.price;
                price_decimals = oracle_cache.price_decimals;
            }
            None => {
                price_decimals = get_price_decimals(&env);
                current_price = AssetOracle::fetch_price(env.clone());
                set_cache(&env, current_price, price_decimals);
            }
        };
        let asset_value_with_decimals =
            U256::from_u128(&env, current_price).mul(&U256::from_u128(&env, asset_amount));
        let value =
            asset_value_with_decimals.div(&U256::from_u128(&env, u128::pow(10, price_decimals)));
        value.to_u128().unwrap()
    }

    fn fetch_forward_prices(env: Env, asset_amounts: Vec<u128>) -> Vec<u128> {
        let price_decimals: u32;
        let current_price: u128;
        let mut forward_prices: Vec<u128> = Vec::new(&env);
        match get_cache(&env) {
            Some(oracle_cache) => {
                current_price = oracle_cache.price;
                price_decimals = oracle_cache.price_decimals;
            }
            None => {
                price_decimals = get_price_decimals(&env);
                current_price = AssetOracle::fetch_price(env.clone());
                set_cache(&env, current_price, price_decimals);
            }
        };
        for asset_amount in asset_amounts {
            let asset_value_with_decimals =
                U256::from_u128(&env, current_price).mul(&U256::from_u128(&env, asset_amount));
            let value = asset_value_with_decimals
                .div(&U256::from_u128(&env, u128::pow(10, price_decimals)));
            forward_prices.push_back(value.to_u128().unwrap());
        }
        forward_prices
    }

    fn fetch_inverse_price(env: Env, asset_value: u128) -> u128 {
        let price_decimals: u32;
        let current_price: u128;
        match get_cache(&env) {
            Some(oracle_cache) => {
                current_price = oracle_cache.price;
                price_decimals = oracle_cache.price_decimals;
            }
            None => {
                price_decimals = get_price_decimals(&env);
                current_price = AssetOracle::fetch_price(env.clone());
                set_cache(&env, current_price, price_decimals);
            }
        };

        let asset_value_with_decimals = U256::from_u128(&env, asset_value)
            .mul(&U256::from_u128(&env, u128::pow(10, price_decimals)));
        let value = asset_value_with_decimals.div(&U256::from_u128(&env, current_price));
        value.to_u128().unwrap()
    }

    fn fetch_inverse_prices(env: Env, asset_values: Vec<u128>) -> Vec<u128> {
        let price_decimals: u32;
        let current_price: u128;
        let mut forward_prices: Vec<u128> = Vec::new(&env);
        match get_cache(&env) {
            Some(oracle_cache) => {
                current_price = oracle_cache.price;
                price_decimals = oracle_cache.price_decimals;
            }
            None => {
                price_decimals = get_price_decimals(&env);
                current_price = AssetOracle::fetch_price(env.clone());
                set_cache(&env, current_price, price_decimals);
            }
        };
        for asset_value in asset_values {
            let asset_value_with_decimals = U256::from_u128(&env, asset_value)
                .mul(&U256::from_u128(&env, u128::pow(10, price_decimals)));
            let value = asset_value_with_decimals.div(&U256::from_u128(&env, current_price));
            forward_prices.push_back(value.to_u128().unwrap());
        }

        forward_prices
    }

    fn get_cached_price(env: Env) -> u128 {
        match get_cache(&env) {
            Some(oracle_cache) => {
                return oracle_cache.price;
            }
            None => {
                return 0;
            }
        }
    }
}

impl_access_control_for!(AssetOracle);

#[cfg(test)]
mod test;
