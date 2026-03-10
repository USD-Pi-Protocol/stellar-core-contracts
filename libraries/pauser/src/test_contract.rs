use crate::Pauser::{self};
use soroban_sdk::{contract, contractimpl, Address, Env};

#[contract]
pub struct Dummy;

#[contractimpl]
impl Dummy {
    pub fn __constructor(env: Env) {
        Pauser::init_pauser(&env);
    }

    pub fn call_init(env: Env) {
        Pauser::init_pauser(&env);
    }

    pub fn pause(env: Env, caller: Address) -> bool {
        Pauser::pause(&env, &caller);
        true
    }

    pub fn unpause(env: Env, caller: Address) -> bool {
        Pauser::unpause(&env, &caller);
        true
    }

    pub fn when_paused(env: Env) -> bool {
        Pauser::when_paused(&env);
        true
    }

    pub fn when_not_paused(env: Env) -> bool {
        Pauser::when_not_paused(&env);
        true
    }

    pub fn is_paused(env: Env) -> bool {
        Pauser::is_paused(&env)
    }
}
