#![no_std]
use crate::{
    errors::CustomContractError,
    events::{BridgeBurn, BridgeMint, ContractUpgradedEvent},
};
use pauser::{impl_pauser_for, Pauser};
use soroban_sdk::{
    contract, contractimpl, contracttype, panic_with_error, Address, Bytes, BytesN, Env, String,
};
use stbl_core_types::{
    decimal_converter::DecimalConverter, utils::touch_instance, BRIDGE_ROLE, MINTER_ROLE,
    PAUSE_ROLE, UPGRADER_ROLE,
};
use stellar_macros::default_impl;
use stellar_tokens::fungible::{burnable::FungibleBurnable, Base, FungibleToken};

use access_control::{impl_access_control_for, AccessControl};

pub(crate) mod errors;
pub mod events;

/// Internal storage keys
#[derive(Clone)]
#[contracttype]
pub enum DataKey {
    Version,
}

pub const MAX_CAP: u128 = 10u128.pow(28);

// ---------- small helpers for storage ----------

fn get_version(env: &Env) -> u64 {
    let key = DataKey::Version;
    touch_instance(env);
    env.storage().instance().get(&key).unwrap_or(0)
}

fn set_version(env: &Env, version: u64) {
    let key = DataKey::Version;
    env.storage().instance().set(&key, &version);
    touch_instance(env);
}

// ----------------- main contract -----------------

#[contract]
pub struct StblToken;

#[contractimpl]
impl StblToken {
    pub fn __constructor(env: Env, caller: Address, name: String, symbol: String, decimals: u32) {
        caller.require_auth();
        AccessControl::init_access_control(&env, &caller);
        AccessControl::_grant_role(&env, &caller, &String::from_str(&env, UPGRADER_ROLE));
        Pauser::init_pauser(&env);

        set_version(&env, 1);
        Base::set_metadata(&env, decimals, name, symbol);
    }

    /// Authorizes contract upgrades and increments version counter
    pub fn upgrade(env: Env, caller: Address, new_wasm_hash: BytesN<32>) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, UPGRADER_ROLE));

        let ver = get_version(&env);

        env.deployer()
            .update_current_contract_wasm(new_wasm_hash.clone());
        set_version(&env, ver + 1);
        env.events().publish_event(&ContractUpgradedEvent {
            new_impl: new_wasm_hash,
        });
    }

    pub fn version(env: Env) -> u64 {
        get_version(&env)
    }

    /// mint: mint tokens using MINTER_ROLE access
    pub fn mint(env: Env, caller: Address, to: Address, amount: u128) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, MINTER_ROLE));
        Pauser::when_not_paused(&env);

        let current_total_supply = Base::total_supply(&env) as u128;
        if (current_total_supply + amount) > MAX_CAP {
            panic_with_error!(env, CustomContractError::MaxCapReached);
        }

        Base::mint(&env, &to, DecimalConverter::convert_to_i128(&env, amount));
    }

    /// bridge_mint: mint tokens using BRIDGE_ROLE access
    pub fn bridge_mint(env: Env, caller: Address, to: Address, amount: u128, data: Bytes) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, BRIDGE_ROLE));
        Pauser::when_not_paused(&env);

        let current_total_supply = Base::total_supply(&env) as u128;
        if (current_total_supply + amount) > MAX_CAP {
            panic_with_error!(env, CustomContractError::MaxCapReached);
        }
        Base::mint(&env, &to, DecimalConverter::convert_to_i128(&env, amount));
        env.events().publish_event(&BridgeMint { to, amount, data });
    }

    /// bridge_burn: burn tokens using BRIDGE_ROLE access
    pub fn bridge_burn(env: Env, caller: Address, from: Address, amount: u128, data: Bytes) {
        // Skipping auth call since BurnFrom will do that part
        AccessControl::require_role(&env, &caller, &String::from_str(&env, BRIDGE_ROLE));
        Pauser::when_not_paused(&env);

        Base::burn_from(
            &env,
            &caller,
            &from,
            DecimalConverter::convert_to_i128(&env, amount),
        );
        env.events()
            .publish_event(&BridgeBurn { from, amount, data });
    }
}

impl_access_control_for!(StblToken);
impl_pauser_for!(StblToken, PAUSE_ROLE);

#[default_impl]
#[contractimpl]
impl FungibleToken for StblToken {
    type ContractType = Base;
}

#[default_impl]
#[contractimpl]
impl FungibleBurnable for StblToken {}

mod test;
