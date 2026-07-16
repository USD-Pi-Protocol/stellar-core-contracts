#![no_std]
use soroban_sdk::{contract, contractimpl, contracttype, panic_with_error, Address, Env, String, Vec};

use access_control::{impl_access_control_for, AccessControl};
use stbl_core_interfaces::register::StblRegisterClient;
use stbl_core_types::{
    asset_definition::{AssetStatus, FEES_CONSTANT},
    utils::touch_instance,
    DEFAULT_ADMIN_ROLE,
};

use crate::{errors::CustomContractError, events::FeesUpdateEvent};

pub(crate) mod errors;
pub mod events;

/// Internal storage keys
#[derive(Clone)]
#[contracttype]
pub enum DataKey {
    Register,
}

// ---------- small helpers for storage ----------

fn get_register_address(env: &Env) -> Address {
    touch_instance(env);
    env.storage().instance().get(&DataKey::Register).unwrap()
}

fn set_register_address(env: &Env, address: &Address) {
    env.storage().instance().set(&DataKey::Register, address);
    touch_instance(env);
}

// ----------------- main contract -----------------

const CONTRACT_NAME: &str = "STBL_PEG_FEE_MANAGER";
// 1_00_00 => (major, minor, patch)
const CONTRACT_VERSION: u32 = 10000;

/// PegFeeManager
#[contract]
pub struct PegFeeManager;

#[contractimpl]
impl PegFeeManager {
    pub fn __constructor(env: Env, caller: Address, register: Address) {
        caller.require_auth();

        if register == env.current_contract_address() {
            panic_with_error!(&env, CustomContractError::InvalidRegisterAddress);
        }

        AccessControl::init_access_control(&env, &caller);
        set_register_address(&env, &register);
    }

    /// Updates the minting (deposit) fee and withdrawal fee uniformly across
    /// every `Enabled` asset class registered on the Register contract --
    /// A `FeesUpdateEvent` is emitted summarizing which asset ids were
    /// updated and which were skipped.
    pub fn update_fees(env: Env, caller: Address, deposit_fee: u128, withdraw_fee: u128) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, DEFAULT_ADMIN_ROLE));

        if deposit_fee > FEES_CONSTANT || withdraw_fee > FEES_CONSTANT {
            panic_with_error!(&env, CustomContractError::InvalidFeePercentage);
        }

        let register = get_register_address(&env);
        let register_client = StblRegisterClient::new(&env, &register);
        let self_addr = env.current_contract_address();

        let counter = register_client.fetch_counter();

        let mut updated_ids: Vec<u64> = Vec::new(&env);
        let mut skipped_ids: Vec<u64> = Vec::new(&env);

        let mut id: u64 = 1;
        while id <= counter {
            match register_client.fetch_asset_data(&id) {
                Some(asset) => {
                    let new_total = deposit_fee
                        .saturating_add(withdraw_fee)
                        .saturating_add(asset.insurance_fees)
                        .saturating_add(asset.cut);

                    let eligible =
                        asset.status == AssetStatus::Enabled && new_total <= FEES_CONSTANT;

                    if eligible {
                        register_client.set_fees(
                            &self_addr,
                            &id,
                            &deposit_fee,
                            &withdraw_fee,
                            &asset.yield_fees,
                            &asset.insurance_fees,
                        );
                        updated_ids.push_back(id);
                    } else {
                        skipped_ids.push_back(id);
                    }
                }
                None => {
                    skipped_ids.push_back(id);
                }
            }
            id += 1;
        }

        env.events().publish_event(&FeesUpdateEvent {
            deposit_fee,
            withdraw_fee,
            updated_ids,
            skipped_ids,
        });
    }

    // ---------- views ----------

    pub fn get_contract_version(env: Env) -> (String, u32) {
        (String::from_str(&env, CONTRACT_NAME), CONTRACT_VERSION)
    }

    pub fn fetch_register(env: Env) -> Address {
        get_register_address(&env)
    }
}

impl_access_control_for!(PegFeeManager);

#[cfg(feature = "test-contract")]
mod test;
