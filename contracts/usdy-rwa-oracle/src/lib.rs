#![no_std]
use crate::{
    errors::UsdyOracleError,
    events::{ContractUpgradedEvent, PriceUpdated},
};
use pauser::{Pauser, impl_pauser_for};
use sep_40_oracle::{Asset, PriceData, PriceFeedTrait};
use soroban_sdk::{
    Address, BytesN, Env, String, Symbol, Vec, contract, contractimpl, contracttype, log,
    panic_with_error, vec,
};
use stbl_core_types::{
    DEFAULT_ADMIN_ROLE, EXECUTOR_ROLE, PAUSE_ROLE, UPGRADER_ROLE, utils::touch_instance,
};

use crate::events::{ConfigUpdated, OracleInitialized};
use access_control::{AccessControl, impl_access_control_for};

pub(crate) mod errors;
pub mod events;

/// Internal storage keys
#[derive(Clone)]
#[contracttype]
pub enum DataKey {
    PriceData,
    PriceConfig,
    AssetConfig,
}

// ---------- small helpers for storage ----------

fn set_price_data(env: &Env, price: i128, timestamp: u64) {
    let key = DataKey::PriceData;
    env.storage().instance().set(&key, &(price, timestamp));
}

fn get_price_data(env: &Env) -> (i128, u64) {
    let key = DataKey::PriceData;
    touch_instance(env);
    env.storage().instance().get(&key).unwrap()
}

fn set_price_config(env: &Env, max_deviation_bps: u32, max_age_seconds: u64) {
    let key = DataKey::PriceConfig;
    env.storage()
        .instance()
        .set(&key, &(max_deviation_bps, max_age_seconds));
}

fn get_price_config(env: &Env) -> (u32, u64) {
    let key = DataKey::PriceConfig;
    env.storage().instance().get(&key).unwrap()
}

fn get_asset_config(env: &Env) -> (Asset, Asset, u32) {
    let key = DataKey::AssetConfig;
    env.storage().instance().get(&key).unwrap()
}

pub fn is_supported_asset(env: &Env, asset: &Asset) -> bool {
    let configured = get_asset_config(env).1;
    match (asset, &configured) {
        (Asset::Stellar(a), Asset::Stellar(b)) => a == b,
        (Asset::Other(a), Asset::Other(b)) => a == b,
        _ => false,
    }
}

// --------------- Contract Version ----------------
const CONTRACT_NAME: &str = "STBL_USDY_ORACLE_CONTRACT";
// 1_00_00 => (major, minor, patch)
const CONTRACT_VERSION: u32 = 1_00_01;
const MAX_DEVIATION_BPS: u32 = 500;
const MAX_AGE_SECONDS: u64 = 1209600; // 60 * 60 * 24 * 14
const MAX_DECIMAL_SUPPORT: u32 = 18;

// ----------------- main contract -----------------

#[contract]
pub struct UsdyOracle;

#[contractimpl]
impl UsdyOracle {
    pub fn __constructor(
        env: Env,
        caller: Address,
        asset_addr: Address,
        initial_price: i128,
        max_deviation_bps: u32,
        max_age_seconds: u64,
        decimals: u32,
    ) {
        caller.require_auth();
        AccessControl::init_access_control(&env, &caller);
        AccessControl::_grant_role(&env, &caller, &String::from_str(&env, UPGRADER_ROLE));
        Pauser::init_pauser(&env);

        if initial_price <= 0 {
            panic_with_error!(&env, UsdyOracleError::InvalidPrice);
        }
        if max_deviation_bps == 0 || max_deviation_bps > MAX_DEVIATION_BPS {
            panic_with_error!(&env, UsdyOracleError::InvalidDeviation);
        }
        if max_age_seconds == 0 || max_age_seconds > MAX_AGE_SECONDS {
            panic_with_error!(&env, UsdyOracleError::InvalidAge);
        }
        if decimals == 0 || decimals > MAX_DECIMAL_SUPPORT {
            panic_with_error!(&env, UsdyOracleError::InvalidDecimal);
        }

        let key = DataKey::AssetConfig;
        env.storage().instance().set(
            &key,
            &(
                Asset::Other(Symbol::new(&env, "USD")),
                Asset::Stellar(asset_addr.clone()),
                decimals,
            ),
        );
        let timestamp: u64 = env.ledger().timestamp();
        set_price_data(&env, initial_price, timestamp);
        set_price_config(&env, max_deviation_bps, max_age_seconds);

        env.events().publish_event(&OracleInitialized {
            caller,
            asset_addr,
            initial_price,
            max_deviation_bps,
            max_age_seconds,
            decimals,
            timestamp,
        });
    }

    /// Authorizes contract upgrades and increments version counter
    pub fn upgrade(env: Env, caller: Address, new_wasm_hash: BytesN<32>) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, UPGRADER_ROLE));

        env.deployer()
            .update_current_contract_wasm(new_wasm_hash.clone());
        env.events().publish_event(&ContractUpgradedEvent {
            new_impl: new_wasm_hash,
        });
    }

    // ---------- Admin Calls ----------
    pub fn update_config(env: Env, caller: Address, max_deviation_bps: u32, max_age_seconds: u64) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, DEFAULT_ADMIN_ROLE));

        if max_deviation_bps == 0 || max_deviation_bps > MAX_DEVIATION_BPS {
            panic_with_error!(&env, UsdyOracleError::InvalidDeviation);
        }
        if max_age_seconds == 0 || max_age_seconds > MAX_AGE_SECONDS {
            panic_with_error!(&env, UsdyOracleError::InvalidAge);
        }

        let old_config = get_price_config(&env);
        set_price_config(&env, max_deviation_bps, max_age_seconds);

        env.events().publish_event(&ConfigUpdated {
            caller,
            old_max_deviation_bps: old_config.0,
            new_max_deviation_bps: max_deviation_bps,
            old_max_age_seconds: old_config.1,
            new_max_age_seconds: max_age_seconds,
        });
    }

    // ---------- update oracle value ----------
    pub fn update_price(env: Env, caller: Address, new_price: i128) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, EXECUTOR_ROLE));
        Pauser::when_not_paused(&env);

        let timestamp = env.ledger().timestamp();
        let max_deviation_bps: u32 = get_price_config(&env).0;
        let old_price_data: (i128, u64) = get_price_data(&env);
        let bps_constant: i128 = 10000;
        let left_price_range =
            (old_price_data.0 * (bps_constant - max_deviation_bps as i128)) / bps_constant;
        let right_price_range =
            (old_price_data.0 * (bps_constant + max_deviation_bps as i128)) / bps_constant;
        if new_price > right_price_range || new_price < left_price_range || new_price <= 0 {
            panic_with_error!(&env, UsdyOracleError::InvalidPrice);
        }
        set_price_data(&env, new_price, timestamp);

        env.events().publish_event(&PriceUpdated {
            caller,
            old_price: old_price_data.0,
            new_price,
            old_timestamp: old_price_data.1,
            new_timestamp: timestamp,
        });
    }

    // ---------- views ----------
    pub fn get_contract_version(env: Env) -> (String, u32) {
        (String::from_str(&env, CONTRACT_NAME), CONTRACT_VERSION)
    }
}

#[contractimpl]
impl PriceFeedTrait for UsdyOracle {
    // What currency prices are quoted IN
    fn base(env: Env) -> Asset {
        get_asset_config(&env).0.clone()
    }

    // What assets this oracle provides prices FOR
    fn assets(env: Env) -> Vec<Asset> {
        vec![&env, get_asset_config(&env).1.clone()]
    }

    // Price precision — 7 is Stellar standard
    fn decimals(env: Env) -> u32 {
        get_asset_config(&env).2
    }

    // How often price updates in seconds
    fn resolution(env: Env) -> u32 {
        get_price_config(&env).1 as u32 / 10
    }

    // Price at a specific timestamp
    fn price(env: Env, asset: Asset, _timestamp: u64) -> Option<PriceData> {
        if !is_supported_asset(&env, &asset) {
            return None;
        }
        // Historical pricing data is not maintained by this implementation.
        None
    }

    // Last N price records
    fn prices(env: Env, asset: Asset, _records: u32) -> Option<Vec<PriceData>> {
        if !is_supported_asset(&env, &asset) {
            return None;
        }
        // Historical pricing data is not maintained by this implementation.
        None
    }

    // Latest price for an asset
    fn lastprice(env: Env, asset: Asset) -> Option<PriceData> {
        if !is_supported_asset(&env, &asset) {
            return None;
        }
        let price_data = get_price_data(&env);
        let price_config = get_price_config(&env);
        let now = env.ledger().timestamp();
        let age = now.saturating_sub(price_data.1);
        if price_config.1 >= age {
            Some(PriceData {
                price: price_data.0,
                timestamp: price_data.1,
            })
        } else {
            None
        }
    }
}

impl_access_control_for!(UsdyOracle);
impl_pauser_for!(UsdyOracle, PAUSE_ROLE);

mod test;
