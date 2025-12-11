#![no_std]
use pauser::Pauser;
use soroban_sdk::{
    contract, contractimpl, contracttype, panic_with_error, Address, BytesN, Env, String,
};

use crate::events::{
    ContractUpgradedEvent, OracleDisabledEvent, OracleEnabledEvent, OracleSetDecimalsEvent,
    OracleSetPriceThresholdEvent,
};
use access_control::AccessControl;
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

pub const DEFAULT_ADMIN_ROLE: &str = "DEFAULT_ADMIN_ROLE";
pub const UPGRADER_ROLE: &str = "UPGRADER_ROLE";

// ---------- small helpers for storage ----------

fn is_enabled(env: &Env) -> bool {
    let key = DataKey::Enabled;
    env.storage().instance().get(&key).unwrap_or(false)
}

fn get_rwa_oracle(env: &Env) -> Address {
    let key = DataKey::RwaOracle;
    env.storage().instance().get(&key).unwrap()
}

fn get_price_decimals(env: &Env) -> u32 {
    let key = DataKey::PriceDecimals;
    env.storage().instance().get(&key).unwrap()
}

fn get_price_threshold(env: &Env) -> u64 {
    let key = DataKey::PriceThreshold;
    env.storage().instance().get(&key).unwrap()
}

fn update_flag(env: &Env, flag: bool) {
    let key = DataKey::Enabled;
    env.storage().instance().set(&key, &flag);
}

fn set_rwa_oracle(env: &Env, rwa_oracle: &Address) {
    let key = DataKey::RwaOracle;
    env.storage().instance().set(&key, rwa_oracle);
}

fn set_price_decimals(env: &Env, decimals: &u32) {
    let key = DataKey::PriceDecimals;
    env.storage().instance().set(&key, decimals);
}

fn set_price_threshold(env: &Env, threshold: &u64) {
    let key = DataKey::PriceThreshold;
    env.storage().instance().set(&key, threshold);
}

// ----------------- main contract -----------------

#[contract]
pub struct AssetOracle;

#[contractimpl]
impl AssetOracle {
    pub fn __constructor(env: Env, caller: Address, rwa_oracle: Address) {
        caller.require_auth();
        AccessControl::init_access_control(&env, &caller);
        AccessControl::grant_role(
            &env,
            &caller,
            &caller,
            &String::from_str(&env, UPGRADER_ROLE),
        );

        set_rwa_oracle(&env, &rwa_oracle);
        set_price_decimals(&env, &0);
        set_price_threshold(&env, &0);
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

    fn enable_oracle(env: Env, caller: Address) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, DEFAULT_ADMIN_ROLE));

        assert_eq!(is_enabled(&env), false);
        update_flag(&env, true);
        env.events().publish_event(&OracleEnabledEvent {});
    }

    fn disable_oracle(env: Env, caller: Address) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, DEFAULT_ADMIN_ROLE));

        assert_eq!(is_enabled(&env), true);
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

        (current_price * asset_amount) / (u128::pow(10, price_decimals))
    }

    fn fetch_inverse_price(env: Env, asset_value: u128) -> u128 {
        let price_decimals = get_price_decimals(&env);
        let current_price = AssetOracle::fetch_price(env.clone());

        (asset_value * u128::pow(10, price_decimals)) / current_price
    }

    // ---------- Access Control ----------
    fn grant_role(env: Env, caller: Address, account: Address, role: String) -> bool {
        AccessControl::grant_role(&env, &caller, &account, &role);
        true
    }

    fn revoke_role(env: Env, caller: Address, account: Address, role: String) -> bool {
        AccessControl::revoke_role(&env, &caller, &account, &role);
        true
    }

    fn renounce_role(env: Env, caller: Address, account: Address, role: String) -> bool {
        AccessControl::renounce_role(&env, &caller, &account, &role);
        true
    }

    fn update_role_admin(env: Env, caller: Address, role: String, new_admin_role: String) -> bool {
        AccessControl::update_role_admin(&env, &caller, &role, &new_admin_role);
        true
    }

    fn has_role(env: Env, account: Address, role: String) -> bool {
        AccessControl::has_role(&env, &account, &role)
    }

    fn get_role_admin(env: Env, role: String) -> String {
        AccessControl::get_role_admin(&env, &role)
    }

    // ---------- Pauser ----------
    fn pause(env: Env, caller: Address) -> bool {
        Pauser::pause(&env, &caller);
        true
    }

    fn unpause(env: Env, caller: Address) -> bool {
        Pauser::unpause(&env, &caller);
        true
    }

    fn is_paused(env: Env) -> bool {
        Pauser::is_paused(&env)
    }
}
#[cfg(feature = "test-contract")]
mod test;
