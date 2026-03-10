use crate::impl_access_control_for;
use crate::AccessControl::{self};
use soroban_sdk::{contract, contractimpl, Address, Env, String};
use stbl_core_types::DEFAULT_ADMIN_ROLE;

#[contract]
pub struct Dummy;

#[contractimpl]
impl Dummy {
    pub fn __constructor(env: Env, caller: Address) {
        caller.require_auth();
        AccessControl::init_access_control(&env, &caller);
    }

    pub fn call_init(env: Env, caller: Address) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, DEFAULT_ADMIN_ROLE));
        AccessControl::init_access_control(&env, &caller);
    }
}

impl_access_control_for!(Dummy);
