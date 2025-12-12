#![no_std]
use crate::events::{BridgeBurn, BridgeMint, ContractUpgradedEvent};
use pauser::{impl_pauser_for, Pauser};
use soroban_sdk::{contract, contractimpl, contracttype, Address, Bytes, BytesN, Env, String};
use stellar_macros::default_impl;
use stellar_tokens::fungible::{burnable::FungibleBurnable, Base, FungibleToken};

use access_control::{impl_access_control_for, AccessControl};

pub mod events;

/// Internal storage keys
#[derive(Clone)]
#[contracttype]
pub enum DataKey {
    Version,
}

pub const DEFAULT_ADMIN_ROLE: &str = "DEFAULT_ADMIN_ROLE";
pub const BRIDGE_ROLE: &str = "BRIDGE_ROLE";
pub const PAUSE_ROLE: &str = "PAUSE_ROLE";
pub const MINTER_ROLE: &str = "MINTER_ROLE";
pub const UPGRADER_ROLE: &str = "UPGRADER_ROLE";
pub const MAX_CAP: u128 = 10u128.pow(28);

// ---------- small helpers for storage ----------

fn get_version(env: &Env) -> u64 {
    let key = DataKey::Version;
    env.storage().instance().get(&key).unwrap_or(0)
}

fn set_version(env: &Env, version: u64) {
    let key = DataKey::Version;
    env.storage().instance().set(&key, &version);
}

// ----------------- main contract -----------------

#[contract]
pub struct StblToken;

#[contractimpl]
impl StblToken {
    pub fn __constructor(env: Env, caller: Address) {
        caller.require_auth();
        AccessControl::init_access_control(&env, &caller);
        AccessControl::grant_role(
            &env,
            &caller,
            &caller,
            &String::from_str(&env, UPGRADER_ROLE),
        );

        Base::set_metadata(
            &env,
            18,
            String::from_str(&env, "STBL_Token - STBL Governance Token"),
            String::from_str(&env, "STBL"),
        );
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
            panic!("STBL_MaxCapReached");
        }

        Base::mint(&env, &to, amount as i128);
    }

    /// bridge_mint: mint tokens using BRIDGE_ROLE access
    pub fn bridge_mint(env: Env, caller: Address, to: Address, amount: u128, data: Bytes) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, BRIDGE_ROLE));
        Pauser::when_not_paused(&env);

        let current_total_supply = Base::total_supply(&env) as u128;
        if (current_total_supply + amount) > MAX_CAP {
            panic!("STBL_MaxCapReached");
        }
        Base::mint(&env, &to, amount as i128);
        env.events().publish_event(&BridgeMint { to, amount, data });
    }

    /// bridge_burn: burn tokens using BRIDGE_ROLE access
    pub fn bridge_burn(env: Env, caller: Address, from: Address, amount: u128, data: Bytes) {
        // Skipping auth call since BurnFrom will do that part
        // caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, BRIDGE_ROLE));
        Pauser::when_not_paused(&env);

        Base::burn_from(&env, &caller, &from, amount as i128);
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
