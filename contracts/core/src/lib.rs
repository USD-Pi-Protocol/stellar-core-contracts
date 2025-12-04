#![no_std]
use crate::events::{ContractUpgradedEvent, ExitEvent, PutEvent};
use pauser::Pauser;
use soroban_sdk::{contract, contractimpl, contracttype, Address, BytesN, Env, String, Symbol};
use soroban_sdk::{vec, IntoVal, Val};

use access_control::AccessControl;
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

        let usst_address: Address = env
            .invoke_contract::<Address>(
                &registry,
                &Symbol::new(&env, "fetch_usst_token"),
                vec![&env],
            )
            .try_into()
            .unwrap();
        set_usst_address(&env, &usst_address);

        let yld_address: Address = env
            .invoke_contract::<Address>(
                &registry,
                &Symbol::new(&env, "fetch_yld_token"),
                vec![&env],
            )
            .try_into()
            .unwrap();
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
    pub fn put(env: Env, caller: Address, to: Address, meta: YLDMetadata) -> u64 {
        caller.require_auth();
        let registry = get_registry_address(&env);

        // call registry.fetchAssetData(asset_id)
        let asset_data_raw: Option<AssetDefinition> = env
            .invoke_contract::<Option<AssetDefinition>>(
                &registry,
                &Symbol::new(&env, "fetch_asset_data"),
                vec![&env, Val::from_payload(meta.asset_id)],
            )
            .try_into()
            .unwrap();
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
        let limit_reached: bool = env
            .invoke_contract::<bool>(
                &registry,
                &Symbol::new(&env, "is_deposit_limit_reached"),
                vec![
                    &env,
                    Val::from_payload(meta.asset_id),
                    Val::from_payload(meta.stable_value_net),
                ],
            )
            .try_into()
            .unwrap();
        if limit_reached {
            panic!("STBL_MaxLimitReached");
        }

        // increment deposit tracking
        let _: () = env
            .invoke_contract::<()>(
                &registry,
                &Symbol::new(&env, "increment_asset_deposits"),
                vec![
                    &env,
                    Val::from_payload(meta.asset_id),
                    Val::from_payload(meta.stable_value_net),
                ],
            )
            .try_into()
            .unwrap();

        // mint USST via USST.mint(to, amount)
        let usst = get_usst_address(&env);
        let _: () = env
            .invoke_contract::<()>(
                &usst,
                &Symbol::new(&env, "mint"),
                vec![&env, to.to_val(), Val::from_payload(meta.stable_value_net)],
            )
            .try_into()
            .unwrap();

        // mint YLD via YLD.mint(to, meta)
        let yld = get_yld_address(&env);

        let meta_val: Val = meta.into_val(&env);
        // We assume YLD.mint returns u64 nft id
        let nft_id: u64 = env
            .invoke_contract::<u64>(
                &yld,
                &Symbol::new(&env, "mint"),
                vec![&env, to.to_val(), meta_val],
            )
            .try_into()
            .unwrap();

        // emit putEvent
        env.events().publish_event(&PutEvent {
            asset_id: meta.asset_id,
            to: to.clone(),
            meta: meta.clone(),
            nft_id,
        });

        nft_id
    }

    /// exit: burn tokens and decrement deposits
    pub fn exit(
        env: Env,
        caller: Address,
        asset_id: u64,
        from: Address,
        token_id: u64,
        value: u64,
    ) {
        // validate issuer & asset active
        caller.require_auth();
        let registry = get_registry_address(&env);
        let asset_data_raw: Option<AssetDefinition> = env
            .invoke_contract::<Option<AssetDefinition>>(
                &registry,
                &Symbol::new(&env, "fetch_asset_data"),
                vec![&env, Val::from_payload(asset_id)],
            )
            .try_into()
            .unwrap();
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
        let _: () = env
            .invoke_contract::<()>(
                &usst,
                &Symbol::new(&env, "burn"),
                vec![&env, from.to_val(), Val::from_payload(value)],
            )
            .try_into()
            .unwrap();

        let yld = get_yld_address(&env);
        let _: () = env
            .invoke_contract::<()>(
                &yld,
                &Symbol::new(&env, "burn"),
                vec![&env, from.to_val(), Val::from_payload(token_id)],
            )
            .try_into()
            .unwrap();

        // decrement deposits
        let _: () = env
            .invoke_contract::<()>(
                &registry,
                &Symbol::new(&env, "decrement_asset_deposits"),
                vec![&env, Val::from_payload(asset_id), Val::from_payload(value)],
            )
            .try_into()
            .unwrap();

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
