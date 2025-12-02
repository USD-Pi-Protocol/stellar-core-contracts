#![no_std]

use soroban_sdk::{contracttype, Address, Env, String};

// #[cfg(feature = "testcontract")]
pub mod test_contract;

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
        let is_init_already: bool = env
            .storage()
            .instance()
            .get(&key).unwrap_or(false);
        assert_eq!(is_init_already, false, "Access Control: State already Initialized");
        AccessControl::_grant_role(env, account, &role);
        env
            .storage()
            .instance()
            .set(&key, &true);
    }

    // -------------------
    // Returns `true` if `account` has been granted `role`.
    // -------------------
    pub fn has_role(env: &Env, address: &Address, role: &String) -> bool {
        let key = get_role_key(role, address);
        env
            .storage()
            .instance()
            .get(&key).unwrap_or(false)
    }

    // -------------------
    // Returns the admin role that controls `role`.
    // -------------------
    pub fn get_role_admin(env: &Env, role: &String) -> String {
        let key = get_role_admin_key(role);
        env
            .storage()
            .instance()
            .get(&key).unwrap_or(String::from_str(env, "DEFAULT_ADMIN_ROLE"))
    }

    fn _update_role_admin(env: &Env, role: &String, new_admin_role: &String) {
        let key = get_role_admin_key(role);
        env
            .storage()
            .instance()
            .set(&key, new_admin_role);
    }

    // -------------------
    // Set role (no auth check here - caller handles it)
    // -------------------
    pub fn update_role_admin(env: &Env, caller: &Address, role: &String, new_admin_role: &String) {
        AccessControl::require_admin_role(env, caller, role);
        AccessControl::_update_role_admin(env, role, new_admin_role);
    }

    fn _grant_role(env: &Env, account: &Address, role: &String) {
        let key = get_role_key(role, account);
        env
            .storage()
            .instance()
            .set(&key, &true);
    }

    // -------------------
    // Grant role (only Admin can grant)
    // -------------------
    pub fn grant_role(env: &Env, caller: &Address, account: &Address, role: &String) {
        AccessControl::require_admin_role(env, caller, role);
        AccessControl::_grant_role(env, account, role);
    }

    fn _revoke_role(env: &Env, account: &Address, role: &String) {
        let key = get_role_key(role, account);
        env
            .storage()
            .instance()
            .remove(&key);
    }

    // -------------------
    // Revoke role - only admin can revoke
    // -------------------
    pub fn revoke_role(env: &Env, caller: &Address, account: &Address, role: &String) {
        AccessControl::require_admin_role(env, caller, role);
        
        AccessControl::_revoke_role(env, account, role);
    }

    // -------------------
    // Renounce role - revoke own role access
    // -------------------
    pub fn renounce_role(env: &Env, caller: &Address, account: &Address, role: &String) {
        assert_eq!(caller, account);
        AccessControl::require_role(env, caller, role);
        
        AccessControl::_revoke_role(env, account, role);
    }

    // -------------------
    // Check if caller has role's admin role
    // -------------------
    fn require_admin_role(env: &Env, caller: &Address, role: &String) {
        let current_role_admin = AccessControl::get_role_admin(env, role);
        let has_role = AccessControl::has_role(env, caller, &current_role_admin);

        if !has_role {
            panic!("Access denied: missing role");
        }

        // Must sign
        caller.require_auth();
    }

    // -------------------
    // Check if caller has role
    // -------------------
    pub fn require_role(env: &Env, caller: &Address, role: &String) {
        let has_role = AccessControl::has_role(env, caller, &role);
        if !has_role {
            panic!("Access denied: missing role");
        }

        // Must sign
        caller.require_auth();
    }
}

mod test;