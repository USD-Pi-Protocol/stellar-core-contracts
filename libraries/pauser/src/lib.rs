#![no_std]

use soroban_sdk::{contracttype, panic_with_error, Address, Env};
use stbl_core_types::utils::touch_instance;

use crate::{
    errors::CustomContractError,
    events::{Paused, Unpaused},
};
pub(crate) mod errors;
pub mod events;
pub mod macros;

#[derive(Clone)]
#[contracttype]
enum DataKey {
    Paused,
}

fn get_key() -> DataKey {
    DataKey::Paused
}

// -------------------
// Pauser Library
// -------------------
pub struct Pauser;

impl Pauser {
    pub fn init_pauser(env: &Env) {
        let key = get_key();
        if env
            .storage()
            .instance()
            .get::<DataKey, bool>(&key)
            .is_some()
        {
            panic_with_error!(env, CustomContractError::AlreadyInitialized);
        }
        env.storage().instance().set(&key, &false);
        touch_instance(&env);
    }

    // -------------------
    // Returns `true` if paused.
    // -------------------
    pub fn is_paused(env: &Env) -> bool {
        let key = get_key();
        touch_instance(&env);
        env.storage().instance().get(&key).unwrap_or(false)
    }

    fn _paused(env: &Env, flag: bool) {
        let key = get_key();
        env.storage().instance().set(&key, &flag);
        touch_instance(&env);
    }

    // -------------------
    // set Pause state to True
    // -------------------
    pub fn pause(env: &Env, caller: &Address) {
        caller.require_auth();
        Pauser::when_not_paused(env);
        Pauser::_paused(env, true);
        env.events().publish_event(&Paused {
            caller: caller.clone(),
        });
    }

    // -------------------
    // set Pause state to False
    // -------------------
    pub fn unpause(env: &Env, caller: &Address) {
        caller.require_auth();
        Pauser::when_paused(env);
        Pauser::_paused(env, false);
        env.events().publish_event(&Unpaused {
            caller: caller.clone(),
        });
    }

    // -------------------
    // Modifier -> when not paused
    // -------------------
    pub fn when_not_paused(env: &Env) {
        let is_paused: bool = Pauser::is_paused(env);
        if is_paused == true {
            panic_with_error!(env, CustomContractError::Paused);
        }
    }

    // -------------------
    // Modifier -> when paused
    // -------------------
    pub fn when_paused(env: &Env) {
        let is_paused: bool = Pauser::is_paused(env);
        if is_paused == false {
            panic_with_error!(env, CustomContractError::UnPaused);
        }
    }
}

#[cfg(feature = "test-contract")]
mod test;
#[cfg(feature = "test-contract")]
pub mod test_contract;
