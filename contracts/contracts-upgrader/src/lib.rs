#![no_std]
use soroban_sdk::{
    contract, contractimpl, contracttype, panic_with_error, Address, BytesN, Env, String,
};
use stbl_core_types::UPGRADER_ROLE;

use crate::{errors::CustomContractError, events::ContractVersionUpdateEvent};
use access_control::{impl_access_control_for, AccessControl};
use stbl_core_interfaces::register::StblRegisterClient;

pub(crate) mod errors;
pub mod events;

/// Internal storage keys
#[derive(Clone)]
#[contracttype]
pub enum DataKey {
    Cache,
    RwaOracle,
    PriceDecimals,
    PriceThreshold,
    Enabled,
}

// ----------------- main contract -----------------

#[contract]
pub struct ContractUpgrader;

#[contractimpl]
impl ContractUpgrader {
    pub fn __constructor(env: Env, caller: Address) {
        caller.require_auth();
        AccessControl::init_access_control(&env, &caller);
        AccessControl::_grant_role(&env, &caller, &String::from_str(&env, UPGRADER_ROLE));
    }

    /// Explicit upgrade, using registry’s AccessControl for UPGRADER_ROLE
    pub fn upgrade_contract(
        env: Env,
        caller: Address,
        contract: Address,
        new_wasm_hash: BytesN<32>,
    ) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, UPGRADER_ROLE));

        let registry_client = StblRegisterClient::new(&env, &contract);
        let old_contract_version = registry_client.get_contract_version();

        registry_client.upgrade(&env.current_contract_address(), &new_wasm_hash);

        let new_contract_version = registry_client.get_contract_version();

        if old_contract_version.0 != new_contract_version.0 {
            panic_with_error!(&env, CustomContractError::InvalidContractName);
        }
        if old_contract_version.1 >= new_contract_version.1 {
            panic_with_error!(&env, CustomContractError::InvalidContractVersion);
        }
        env.events().publish_event(&ContractVersionUpdateEvent {
            old_name: old_contract_version.0,
            old_version: old_contract_version.1,
            new_name: new_contract_version.0,
            new_version: new_contract_version.1,
        });
    }
}

impl_access_control_for!(ContractUpgrader);
