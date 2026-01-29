use crate::impl_access_control_for;
use crate::AccessControl::{self};
use soroban_sdk::{contract, contractimpl, Address, Env};

#[contract]
pub struct Dummy;

#[contractimpl]
impl Dummy {
    pub fn __constructor(env: Env, caller: Address) {
        caller.require_auth();
        AccessControl::init_access_control(&env, &caller);
    }
}

impl_access_control_for!(Dummy);
