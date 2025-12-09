#![no_std]
use crate::events::{Blacklisted, BridgeBurn, BridgeMint, ContractUpgradedEvent, Unblacklisted};
use pauser::Pauser;
use soroban_sdk::{contract, contractimpl, contracttype, Address, Bytes, BytesN, Env, String};
use stellar_macros::default_impl;
use stellar_tokens::fungible::{burnable::FungibleBurnable, Base, FungibleToken};

use access_control::AccessControl;

pub mod events;

/// Internal storage keys
#[derive(Clone)]
#[contracttype]
pub enum DataKey {
    Version,
    Blacklisted(Address),
}

pub const DEFAULT_ADMIN_ROLE: &str = "DEFAULT_ADMIN_ROLE";
pub const BRIDGE_ROLE: &str = "BRIDGE_ROLE";
pub const PAUSE_ROLE: &str = "PAUSE_ROLE";
pub const MINTER_ROLE: &str = "MINTER_ROLE";
pub const LIST_MANAGER_ROLE: &str = "LIST_MANAGER_ROLE";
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

fn set_blacklist_status(env: &Env, account: &Address, status: bool) {
    if status {
        env.storage()
            .instance()
            .set(&DataKey::Blacklisted(account.clone()), &status);
    } else {
        env.storage()
            .instance()
            .remove(&DataKey::Blacklisted(account.clone()));
    }
}

fn is_blacklisted(env: &Env, account: &Address) -> bool {
    env.storage()
        .instance()
        .get(&DataKey::Blacklisted(account.clone()))
        .unwrap_or(false)
}

// blacklisted address modifier
fn is_address_blacklisted(env: &Env, from: Option<&Address>, to: Option<&Address>) {
    if from.is_some() {
        let account: &Address = from.unwrap();
        if is_blacklisted(&env, account) {
            panic!("STBL_USST_BLACKLISTED_ADDRESS");
        }
    }
    if to.is_some() {
        let account: &Address = to.unwrap();
        if is_blacklisted(&env, account) {
            panic!("STBL_USST_BLACKLISTED_ADDRESS");
        }
    }
}

// ----------------- main contract -----------------

#[contract]
pub struct UsstToken;

#[contractimpl]
impl UsstToken {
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
            String::from_str(&env, "STBL_USST - USST Token"),
            String::from_str(&env, "USST"),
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

    // ---------- views ----------
    pub fn is_blacklisted(env: Env, account: Address) -> bool {
        is_blacklisted(&env, &account)
    }

    pub fn version(env: Env) -> u64 {
        get_version(&env)
    }

    // ---------- Asset Manage Calls ----------

    /// enable_blacklist: adding account into blacklisted mapping for USST Token
    pub fn enable_blacklist(env: Env, caller: Address, account: Address) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, LIST_MANAGER_ROLE));

        assert_eq!(
            is_blacklisted(&env, &account),
            false,
            "STBL_AlreadyBlackListed"
        );
        set_blacklist_status(&env, &account, true);
        env.events().publish_event(&Blacklisted { account });
    }

    /// disable_blacklist: removing account from blacklisted mapping for USST Token
    pub fn disable_blacklist(env: Env, caller: Address, account: Address) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, LIST_MANAGER_ROLE));
        assert_eq!(
            is_blacklisted(&env, &account),
            true,
            "STBL_AlreadyUnBlackListed"
        );
        set_blacklist_status(&env, &account, false);
        env.events().publish_event(&Unblacklisted { account });
    }

    /// mint: mint tokens using MINTER_ROLE access
    pub fn mint(env: Env, caller: Address, to: Address, amount: u128) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, MINTER_ROLE));
        Pauser::when_not_paused(&env);
        is_address_blacklisted(&env, None, Some(&to));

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
        is_address_blacklisted(&env, None, Some(&to));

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
        is_address_blacklisted(&env, Some(&from), None);

        Base::burn_from(&env, &caller, &from, amount as i128);
        env.events()
            .publish_event(&BridgeBurn { from, amount, data });
    }

    // ---------- Access Control ----------
    pub fn grant_role(env: Env, caller: Address, account: Address, role: String) -> bool {
        AccessControl::grant_role(&env, &caller, &account, &role);
        true
    }

    pub fn revoke_role(env: Env, caller: Address, account: Address, role: String) -> bool {
        AccessControl::revoke_role(&env, &caller, &account, &role);
        true
    }

    pub fn renounce_role(env: Env, caller: Address, account: Address, role: String) -> bool {
        AccessControl::renounce_role(&env, &caller, &account, &role);
        true
    }

    pub fn update_role_admin(
        env: Env,
        caller: Address,
        role: String,
        new_admin_role: String,
    ) -> bool {
        AccessControl::update_role_admin(&env, &caller, &role, &new_admin_role);
        true
    }

    pub fn has_role(env: Env, account: Address, role: String) -> bool {
        AccessControl::has_role(&env, &account, &role)
    }

    pub fn get_role_admin(env: Env, role: String) -> String {
        AccessControl::get_role_admin(&env, &role)
    }

    // ---------- Pauser ----------
    pub fn pause(env: Env, caller: Address) -> bool {
        AccessControl::require_role(&env, &caller, &String::from_str(&env, PAUSE_ROLE));
        Pauser::pause(&env, &caller);
        true
    }

    pub fn unpause(env: Env, caller: Address) -> bool {
        AccessControl::require_role(&env, &caller, &String::from_str(&env, PAUSE_ROLE));
        Pauser::unpause(&env, &caller);
        true
    }

    pub fn is_paused(env: Env) -> bool {
        Pauser::is_paused(&env)
    }
}

#[contractimpl]
impl FungibleToken for UsstToken {
    type ContractType = Base;

    // ✅ OVERRIDDEN
    fn transfer(env: &Env, from: Address, to: Address, amount: i128) {
        // ---- custom rules ----
        is_address_blacklisted(&env, Some(&from), Some(&to));

        // ---- call base implementation ----
        Base::transfer(env, &from, &to, amount);
    }

    // ✅ OVERRIDDEN
    fn transfer_from(env: &Env, spender: Address, from: Address, to: Address, amount: i128) {
        // ---- custom rules ----
        is_address_blacklisted(&env, Some(&from), Some(&to));

        // ---- call base implementation ----
        Base::transfer_from(env, &spender, &from, &to, amount);
    }

    fn total_supply(env: &Env) -> i128 {
        Base::total_supply(env)
    }

    fn balance(env: &Env, account: Address) -> i128 {
        Base::balance(env, &account)
    }

    fn allowance(env: &Env, owner: Address, spender: Address) -> i128 {
        Base::allowance(env, &owner, &spender)
    }

    fn approve(env: &Env, owner: Address, spender: Address, amount: i128, live_until_ledger: u32) {
        Base::approve(env, &owner, &spender, amount, live_until_ledger)
    }

    fn decimals(env: &Env) -> u32 {
        Base::decimals(env)
    }

    fn name(env: &Env) -> String {
        Base::name(env)
    }

    fn symbol(env: &Env) -> String {
        Base::symbol(env)
    }
}

#[default_impl]
#[contractimpl]
impl FungibleBurnable for UsstToken {}

mod test;
