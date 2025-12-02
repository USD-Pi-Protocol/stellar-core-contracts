// #[cfg(feature = "testcontract")]
use soroban_sdk::{contract, contractimpl, Address, Env, String};
use crate::AccessControl::{self};

// #[cfg(feature = "testcontract")]
#[contract]
pub struct Dummy;

// #[cfg(feature = "testcontract")]
#[contractimpl]
impl Dummy {
    pub fn __constructor(env: Env, caller: Address) {
        caller.require_auth();
        AccessControl::init_access_control(&env, &caller);
    }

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

    pub fn update_role_admin(env: Env, caller: Address, role: String, new_admin_role: String) -> bool {
        AccessControl::update_role_admin(&env, &caller, &role, &new_admin_role);
        true
    }

    pub fn has_role(env: Env, account: Address, role: String) -> bool {
        AccessControl::has_role(&env, &account, &role)
    }

    pub fn get_role_admin(env: Env, role: String) -> String {
        AccessControl::get_role_admin(&env, &role)
    }
}