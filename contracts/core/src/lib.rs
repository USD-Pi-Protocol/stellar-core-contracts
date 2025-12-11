#![no_std]
use crate::events::{ContractUpgradedEvent, ExitEvent, PutEvent};
use pauser::Pauser;
use soroban_sdk::{contract, contractimpl, contracttype, Address, BytesN, Env, String};

use access_control::AccessControl;
use stbl_core_interfaces::register::StblRegisterClient;
use stbl_core_interfaces::usst_token::UsstTokenClient;
use stbl_core_interfaces::yld_token::YldTokenClient;
use stbl_core_types::asset_definition::{AssetDefinition, YLDMetadata};

pub mod events;
pub mod utils;

/// Internal storage keys
#[derive(Clone)]
#[contracttype]
pub enum DataKey {
    Version,
    Registry,
    USST,
    YLD,
}

pub const DEFAULT_ADMIN_ROLE: &str = "DEFAULT_ADMIN_ROLE";
pub const UPGRADER_ROLE: &str = "UPGRADER_ROLE";

// ---------- small helpers for storage ----------

fn get_version(env: &Env) -> u64 {
    let key = DataKey::Version;
    env.storage().instance().get(&key).unwrap_or(0)
}

fn set_version(env: &Env, version: u64) {
    let key = DataKey::Version;
    env.storage().instance().set(&key, &version);
}

fn get_registry_address(env: &Env) -> Address {
    let key = DataKey::Registry;
    env.storage().instance().get(&key).unwrap()
}

fn set_registry_address(env: &Env, address: &Address) {
    let key = DataKey::Registry;
    env.storage().instance().set(&key, address);
}

fn get_yld_address(env: &Env) -> Address {
    let key = DataKey::YLD;
    env.storage().instance().get(&key).unwrap()
}

fn set_yld_address(env: &Env, address: &Address) {
    let key = DataKey::YLD;
    env.storage().instance().set(&key, address);
}

fn get_usst_address(env: &Env) -> Address {
    let key = DataKey::USST;
    env.storage().instance().get(&key).unwrap()
}

fn set_usst_address(env: &Env, address: &Address) {
    let key = DataKey::USST;
    env.storage().instance().set(&key, address);
}

// ----------------- main contract -----------------

#[contract]
pub struct StblCore;

#[contractimpl]
impl StblCore {
    pub fn __constructor(env: Env, caller: Address, registry: Address) {
        caller.require_auth();
        AccessControl::init_access_control(&env, &caller);

        set_registry_address(&env, &registry);

        let stbl_register_client = StblRegisterClient::new(&env, &registry);
        let usst_address: Address = stbl_register_client.fetch_usst_token();
        let yld_address: Address = stbl_register_client.fetch_yld_token();

        set_usst_address(&env, &usst_address);
        set_yld_address(&env, &yld_address);
        set_version(&env, 1);
    }

    /// Authorizes contract upgrades and increments version counter
    pub fn upgrade(env: Env, caller: Address, new_wasm_hash: BytesN<32>) {
        AccessControl::require_role(&env, &caller, &String::from_str(&env, UPGRADER_ROLE));

        let ver = get_version(&env);
        set_version(&env, ver + 1);

        env.deployer()
            .update_current_contract_wasm(new_wasm_hash.clone());

        env.events().publish_event(&ContractUpgradedEvent {
            new_impl: new_wasm_hash,
        });
    }

    pub fn version(env: Env) -> u64 {
        get_version(&env)
    }

    /// put: issue USST and YLD for asset
    /// Note: For cross-contract calls we use `invoke_contract` placeholders — replace with your clients
    pub fn put(env: Env, caller: Address, to: Address, meta: YLDMetadata) -> u32 {
        caller.require_auth();
        let registry = get_registry_address(&env);

        // call registry.fetchAssetData(asset_id)
        let stbl_register_client = StblRegisterClient::new(&env, &registry);
        let asset_data_raw: Option<AssetDefinition> =
            stbl_register_client.fetch_asset_data(&meta.asset_id);

        if asset_data_raw.is_none() {
            panic!("STBL_AssetNotFound");
        }
        let asset_data: AssetDefinition = asset_data_raw.unwrap();

        // Check issuer and asset status
        // AssetDefinitionLib::isIssuer / isActive are available in your stbl-core-types lib — call them
        if !asset_data.is_issuer(&caller) {
            panic!("STBL_UnauthorizedIssuer");
        }
        if !asset_data.is_active() {
            panic!("STBL_AssetDisabled");
        }

        // Check deposit limit via registry.isDepositLimitReached(_id, amount)
        let limit_reached: bool =
            stbl_register_client.is_deposit_limit_reached(&meta.asset_id, &meta.stable_value_net);
        if limit_reached {
            panic!("STBL_MaxLimitReached");
        }

        // increment deposit tracking
        let _: () = stbl_register_client.increment_asset_deposits(
            &env.current_contract_address(),
            &meta.asset_id,
            &meta.stable_value_net,
        );

        // mint USST via USST.mint(to, amount)
        let usst = get_usst_address(&env);
        let usst_token_client = UsstTokenClient::new(&env, &usst);
        let _: () =
            usst_token_client.mint(&env.current_contract_address(), &to, &meta.stable_value_net);

        // mint YLD via YLD.mint(to, meta)
        let yld = get_yld_address(&env);

        // We assume YLD.mint returns u64 nft id
        let yld_token_client = YldTokenClient::new(&env, &yld);
        let token_id: u32 = yld_token_client.mint(&env.current_contract_address(), &to, &meta);

        // emit putEvent
        env.events().publish_event(&PutEvent {
            asset_id: meta.asset_id,
            to: to.clone(),
            meta: meta.clone(),
            token_id,
        });

        token_id
    }

    /// exit: burn tokens and decrement deposits
    pub fn exit(
        env: Env,
        caller: Address,
        asset_id: u64,
        from: Address,
        token_id: u32,
        value: u128,
    ) {
        // validate issuer & asset active
        caller.require_auth();
        let registry = get_registry_address(&env);
        let stbl_register_client = StblRegisterClient::new(&env, &registry);
        let asset_data_raw: Option<AssetDefinition> =
            stbl_register_client.fetch_asset_data(&asset_id);
        if asset_data_raw.is_none() {
            panic!("STBL_AssetNotFound");
        }
        let asset_data: AssetDefinition = asset_data_raw.unwrap();

        if !asset_data.is_issuer(&caller) {
            panic!("STBL_UnauthorizedIssuer");
        }
        if !asset_data.is_active() {
            panic!("STBL_AssetDisabled");
        }

        // burn USST and YLD
        let usst = get_usst_address(&env);
        let usst_token_client = UsstTokenClient::new(&env, &usst);
        let _: () =
            usst_token_client.burn_from(&env.current_contract_address(), &from, &(value as i128));

        let yld = get_yld_address(&env);
        let yld_token_client = YldTokenClient::new(&env, &yld);
        let _: () = yld_token_client.burn(&env.current_contract_address(), &from, &token_id);

        // decrement deposits
        let _: () = stbl_register_client.decrement_asset_deposits(
            &env.current_contract_address(),
            &asset_id,
            &value,
        );

        env.events().publish_event(&ExitEvent {
            asset_id,
            from,
            amount: value,
            token_id,
        });
    }

    // ---------- views ----------
    pub fn fetch_usst_token(env: Env) -> Address {
        get_usst_address(&env)
    }

    pub fn fetch_yld_token(env: Env) -> Address {
        get_yld_address(&env)
    }

    pub fn fetch_registry(env: Env) -> Address {
        get_registry_address(&env)
    }

    // ---------- Access Control ----------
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

    pub fn update_role_admin(
        env: Env,
        caller: Address,
        role: String,
        new_admin_role: String,
    ) -> bool {
        AccessControl::update_role_admin(&env, &caller, &role, &new_admin_role);
        true
    }

    pub fn has_role(env: Env, account: Address, role: String) -> bool {
        AccessControl::has_role(&env, &account, &role)
    }

    pub fn get_role_admin(env: Env, role: String) -> String {
        AccessControl::get_role_admin(&env, &role)
    }

    // ---------- Pauser ----------
    pub fn pause(env: Env, caller: Address) -> bool {
        Pauser::pause(&env, &caller);
        true
    }

    pub fn unpause(env: Env, caller: Address) -> bool {
        Pauser::unpause(&env, &caller);
        true
    }

    pub fn is_paused(env: Env) -> bool {
        Pauser::is_paused(&env)
    }
}
