#![no_std]
use soroban_sdk::{contracttype, panic_with_error, Address, Env, String};
use stbl_core_types::utils::{touch_instance, touch_persistent};

use crate::{
    errors::CustomContractError,
    events::{RoleAdminChanged, RoleGranted, RoleRevoked},
};

pub(crate) mod errors;
pub mod events;
pub mod macros;

#[derive(Clone)]
#[contracttype]
enum DataKey {
    Init,
    RoleAdmin(String),
    RoleUser(String, Address),
}

fn get_role_key(role: &String, address: &Address) -> DataKey {
    DataKey::RoleUser(role.clone(), address.clone())
}

fn get_role_admin_key(role: &String) -> DataKey {
    DataKey::RoleAdmin(role.clone())
}

// -------------------
// AccessControl Library
// -------------------
pub struct AccessControl;

impl AccessControl {
    pub fn init_access_control(env: &Env, account: &Address) {
        let role: String = String::from_str(env, "DEFAULT_ADMIN_ROLE");
        let key = DataKey::Init;
        let is_init_already: bool = env.storage().instance().get(&key).unwrap_or(false);
        if is_init_already {
            panic_with_error!(env, CustomContractError::AlreadyInitialized);
        }
        AccessControl::_grant_role(env, account, &role);
        env.storage().instance().set(&key, &true);
        touch_instance(&env);
        env.events().publish_event(&RoleGranted {
            role,
            caller: account.clone(),
            account: account.clone(),
        });
    }

    // -------------------
    // Returns `true` if `account` has been granted `role`.
    // -------------------
    pub fn has_role(env: &Env, address: &Address, role: &String) -> bool {
        let key = get_role_key(role, address);
        match env.storage().persistent().get(&key) {
            Some(value) => {
                touch_persistent(&env, &key);
                value
            }
            None => false,
        }
    }

    // -------------------
    // Returns the admin role that controls `role`.
    // -------------------
    pub fn get_role_admin(env: &Env, role: &String) -> String {
        let key = get_role_admin_key(role);
        match env.storage().instance().get(&key) {
            Some(value) => {
                touch_instance(&env);
                value
            }
            None => String::from_str(env, "DEFAULT_ADMIN_ROLE"),
        }
    }

    fn _update_role_admin(env: &Env, role: &String, new_admin_role: &String) {
        let key = get_role_admin_key(role);
        env.storage().instance().set(&key, new_admin_role);
        touch_instance(&env);
    }

    // -------------------
    // Set role (no auth check here - caller handles it)
    // -------------------
    pub fn update_role_admin(env: &Env, caller: &Address, role: &String, new_admin_role: &String) {
        caller.require_auth();
        AccessControl::require_admin_role(env, caller, role);
        let previous_admin_role = AccessControl::get_role_admin(env, role);
        AccessControl::_update_role_admin(env, role, new_admin_role);
        env.events().publish_event(&RoleAdminChanged {
            role: role.clone(),
            previous_admin_role,
            new_admin_role: new_admin_role.clone(),
        });
    }

    pub fn _grant_role(env: &Env, account: &Address, role: &String) {
        let key = get_role_key(role, account);
        env.storage().persistent().set(&key, &true);
        touch_persistent(&env, &key);
    }

    // -------------------
    // Grant role (only Admin can grant)
    // -------------------
    pub fn grant_role(env: &Env, caller: &Address, account: &Address, role: &String) {
        caller.require_auth();
        AccessControl::require_admin_role(env, caller, role);
        AccessControl::_grant_role(env, account, role);
        env.events().publish_event(&RoleGranted {
            role: role.clone(),
            caller: caller.clone(),
            account: account.clone(),
        });
    }

    fn _revoke_role(env: &Env, account: &Address, role: &String) {
        let key = get_role_key(role, account);
        env.storage().persistent().remove(&key);
    }

    // -------------------
    // Revoke role - only admin can revoke
    // -------------------
    pub fn revoke_role(env: &Env, caller: &Address, account: &Address, role: &String) {
        caller.require_auth();
        AccessControl::require_admin_role(env, caller, role);
        AccessControl::_revoke_role(env, account, role);
        env.events().publish_event(&RoleRevoked {
            role: role.clone(),
            caller: caller.clone(),
            account: account.clone(),
        });
    }

    // -------------------
    // Renounce role - revoke own role access
    // -------------------
    pub fn renounce_role(env: &Env, caller: &Address, account: &Address, role: &String) {
        caller.require_auth();
        assert_eq!(caller, account);
        AccessControl::require_role(env, caller, role);
        AccessControl::_revoke_role(env, account, role);
        env.events().publish_event(&RoleRevoked {
            role: role.clone(),
            caller: caller.clone(),
            account: account.clone(),
        });
    }

    // -------------------
    // Check if caller has role's admin role
    // -------------------
    fn require_admin_role(env: &Env, caller: &Address, role: &String) {
        let current_role_admin = AccessControl::get_role_admin(env, role);
        let has_role = AccessControl::has_role(env, caller, &current_role_admin);

        if !has_role {
            panic_with_error!(env, CustomContractError::MissingRole);
        }
    }

    // -------------------
    // Check if caller has role
    // -------------------
    pub fn require_role(env: &Env, caller: &Address, role: &String) {
        let has_role = AccessControl::has_role(env, caller, &role);
        if !has_role {
            panic_with_error!(env, CustomContractError::MissingRole);
        }
    }
}

#[cfg(feature = "test-contract")]
mod test;
#[cfg(feature = "test-contract")]
pub mod test_contract;
