#![no_std]
use soroban_sdk::{contract, contractimpl, contracttype, Address, Env};

/// Internal storage keys
#[derive(Clone)]
#[contracttype]
pub enum DataKey {
    Price,
}

// ---------- small helpers for storage ----------

fn set_price(env: &Env, price: u128, timestamp: u64) {
    let key = DataKey::Price;
    env.storage().instance().set(&key, &(price, timestamp));
}

fn get_price(env: &Env) -> (u128, u64) {
    let key = DataKey::Price;
    env.storage().instance().get(&key).unwrap()
}

// ----------------- main contract -----------------

#[contract]
pub struct RwaOracle;

#[contractimpl]
impl RwaOracle {
    pub fn __constructor(_env: Env, caller: Address) {
        caller.require_auth();
    }

    // ---------- views ----------
    pub fn get_price_data(env: Env) -> (u128, u64) {
        get_price(&env)
    }

    // ---------- update oracle value ----------

    pub fn set_price_data(env: Env, price: u128, timestamp: u64) {
        set_price(&env, price, timestamp)
    }
}

#[cfg(feature = "test-contract")]
mod test;
