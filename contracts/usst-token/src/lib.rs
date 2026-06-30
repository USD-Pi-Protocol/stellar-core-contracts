#![no_std]
use crate::{
    errors::CustomContractError,
    events::{Blacklisted, BridgeBurn, BridgeMint, ContractUpgradedEvent, UnBlacklisted},
};
use pauser::{impl_pauser_for, Pauser};
use soroban_sdk::{
    contract, contractimpl, contracttype, panic_with_error, Address, Bytes, BytesN, Env,
    MuxedAddress, String,
};
use stbl_core_types::{
    decimal_converter::DecimalConverter,
    utils::{touch_instance, touch_persistent},
    BRIDGE_ROLE, LIST_MANAGER_ROLE, MINTER_ROLE, PAUSE_ROLE, UPGRADER_ROLE,
};

use stellar_tokens::fungible::{burnable::FungibleBurnable, Base, FungibleToken};

use access_control::{impl_access_control_for, AccessControl};

pub(crate) mod errors;
pub mod events;

/// Internal storage keys
#[derive(Clone)]
#[contracttype]
pub enum DataKey {
    Version,
    Blacklisted(Address),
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

fn set_blacklist_status(env: &Env, account: &Address, status: bool) {
    let key = DataKey::Blacklisted(account.clone());
    if status {
        env.storage().persistent().set(&key, &status);
        touch_persistent(&env, &key);
    } else {
        env.storage().persistent().remove(&key);
    }
}

fn is_blacklisted(env: &Env, account: &Address) -> bool {
    let key = DataKey::Blacklisted(account.clone());
    match env.storage().persistent().get(&key) {
        Some(value) => {
            touch_persistent(&env, &key);
            value
        }
        None => false,
    }
}

// blacklisted address modifier
fn is_address_blacklisted(env: &Env, from: Option<&Address>, to: Option<&Address>) {
    if from.is_some() {
        let account: &Address = from.unwrap();
        if is_blacklisted(&env, account) {
            panic_with_error!(env, CustomContractError::AccountBlacklisted);
        }
    }
    if to.is_some() {
        let account: &Address = to.unwrap();
        if is_blacklisted(&env, account) {
            panic_with_error!(env, CustomContractError::AccountBlacklisted);
        }
    }
}

// ----------------- main contract -----------------

#[contract]
pub struct UsstToken;

#[contractimpl]
impl UsstToken {
    pub fn __constructor(env: Env, caller: Address, decimals: Option<u32>) {
        caller.require_auth();
        AccessControl::init_access_control(&env, &caller);
        AccessControl::_grant_role(&env, &caller, &String::from_str(&env, UPGRADER_ROLE));
        Pauser::init_pauser(&env);

        let decimals: u32 = decimals.unwrap_or(18);
        set_version(&env, 1);
        Base::set_metadata(
            &env,
            decimals,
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

        if is_blacklisted(&env, &account) {
            panic_with_error!(&env, CustomContractError::AlreadyBlackListed);
        }
        set_blacklist_status(&env, &account, true);
        env.events().publish_event(&Blacklisted { account });
    }

    /// disable_blacklist: removing account from blacklisted mapping for USST Token
    pub fn disable_blacklist(env: Env, caller: Address, account: Address) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, LIST_MANAGER_ROLE));
        if !is_blacklisted(&env, &account) {
            panic_with_error!(&env, CustomContractError::AlreadyUnBlackListed);
        }
        set_blacklist_status(&env, &account, false);
        env.events().publish_event(&UnBlacklisted { account });
    }

    /// mint: mint tokens using MINTER_ROLE access
    pub fn mint(env: Env, caller: Address, to: Address, amount: u128) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, MINTER_ROLE));
        Pauser::when_not_paused(&env);
        is_address_blacklisted(&env, None, Some(&to));

        let current_total_supply = Base::total_supply(&env) as u128;
        if (current_total_supply + amount) > MAX_CAP {
            panic_with_error!(&env, CustomContractError::MaxCapReached);
        }

        Base::mint(&env, &to, DecimalConverter::convert_to_i128(&env, amount));
    }

    /// bridge_mint: mint tokens using BRIDGE_ROLE access
    pub fn bridge_mint(env: Env, caller: Address, to: Address, amount: u128, data: Bytes) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, BRIDGE_ROLE));
        Pauser::when_not_paused(&env);
        is_address_blacklisted(&env, None, Some(&to));

        let current_total_supply = Base::total_supply(&env) as u128;
        if (current_total_supply + amount) > MAX_CAP {
            panic_with_error!(&env, CustomContractError::MaxCapReached);
        }
        Base::mint(&env, &to, DecimalConverter::convert_to_i128(&env, amount));
        env.events().publish_event(&BridgeMint { to, amount, data });
    }

    /// bridge_burn: burn tokens using BRIDGE_ROLE access
    pub fn bridge_burn(env: Env, caller: Address, from: Address, amount: u128, data: Bytes) {
        // Skipping auth call since BurnFrom will do that part
        AccessControl::require_role(&env, &caller, &String::from_str(&env, BRIDGE_ROLE));
        Pauser::when_not_paused(&env);
        is_address_blacklisted(&env, Some(&from), None);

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

#[contractimpl]
impl FungibleToken for UsstToken {
    type ContractType = Base;

    // ✅ OVERRIDDEN
    fn transfer(env: &Env, from: Address, to: MuxedAddress, amount: i128) {
        // ---- custom rules ----
        Pauser::when_not_paused(&env);
        is_address_blacklisted(&env, Some(&from), Some(&to.address()));

        // ---- call base implementation ----
        Base::transfer(env, &from, &to, amount);
    }

    // ✅ OVERRIDDEN
    fn transfer_from(env: &Env, spender: Address, from: Address, to: Address, amount: i128) {
        // ---- custom rules ----
        Pauser::when_not_paused(&env);
        is_address_blacklisted(&env, Some(&spender), None);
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
        // new allowances — prevents indirect USST movement after blacklisting.
        is_address_blacklisted(&env, Some(&owner), Some(&spender));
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

impl_access_control_for!(UsstToken);
impl_pauser_for!(UsstToken, PAUSE_ROLE);

// ✅ OVERRIDDEN — explicit impl so burn paths enforce blacklist + pause
#[contractimpl(contracttrait)]
impl FungibleBurnable for UsstToken {
    // ✅ OVERRIDDEN
    fn burn(env: &Env, from: Address, amount: i128) {
        Pauser::when_not_paused(env);
        is_address_blacklisted(env, Some(&from), None);
        Base::burn(env, &from, amount);
    }

    // ✅ OVERRIDDEN
    fn burn_from(env: &Env, spender: Address, from: Address, amount: i128) {
        Pauser::when_not_paused(env);
        is_address_blacklisted(env, Some(&spender), Some(&from));
        Base::burn_from(env, &spender, &from, amount);
    }
}

mod test;
