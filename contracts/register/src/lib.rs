#![no_std]
use pauser::Pauser;
use soroban_sdk::{contract, contractimpl, contracttype, Address, Bytes, BytesN, Env, String};

use crate::{
    events::{
        AddAssetEvent, AdditionalBufferUpdateEvent, AssetDepositDecrementEvent,
        AssetDepositIncrementEvent, AssetStateUpdateEvent, ContractUpgradedEvent, CoreUpdateEvent,
        CutUpdateEvent, DurationUpdateEvent, FeeUpdateEvent, LimitUpdateEvent, OracleUpdateEvent,
        SetupAssetEvent, TreasuryUpdateEvent,
    },
    utils::{AssetAddresses, FeeStruct},
};
use access_control::AccessControl;
use stbl_core_types::asset_definition::{
    AssetDefinition, AssetStatus, FEES_CONSTANT, /*, StblError */
};

pub mod events;
pub mod utils;

/// Internal storage keys
#[derive(Clone)]
#[contracttype]
pub enum DataKey {
    Version,
    AssetCounter,
    USST,
    YLD,
    Core,
    Treasury,
    Asset(u64),
    AssetDeposits(u64),
}

pub const DEFAULT_ADMIN_ROLE: &str = "DEFAULT_ADMIN_ROLE";
pub const REGISTER_ROLE: &str = "REGISTER_ROLE";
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

fn get_asset_counter(env: &Env) -> u64 {
    let key = DataKey::AssetCounter;
    env.storage().instance().get(&key).unwrap_or(0)
}

fn set_asset_counter(env: &Env, ctr: u64) {
    let key = DataKey::AssetCounter;
    env.storage().instance().set(&key, &ctr);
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

fn get_core_address(env: &Env) -> Address {
    let key = DataKey::Core;
    env.storage().instance().get(&key).unwrap()
}

fn set_core_address(env: &Env, address: &Address) {
    let key = DataKey::Core;
    env.storage().instance().set(&key, address);
}

fn get_treasury_address(env: &Env) -> Address {
    let key = DataKey::Treasury;
    env.storage().instance().get(&key).unwrap()
}

fn set_treasury_address(env: &Env, address: &Address) {
    let key = DataKey::Treasury;
    env.storage().instance().set(&key, address);
}

fn get_asset(env: &Env, id: u64) -> Option<AssetDefinition> {
    env.storage().instance().get(&DataKey::Asset(id))
}

fn set_asset(env: &Env, asset: &AssetDefinition) {
    env.storage()
        .instance()
        .set(&DataKey::Asset(asset.id), asset);
}

fn get_asset_deposits(env: &Env, id: u64) -> u128 {
    env.storage()
        .instance()
        .get(&DataKey::AssetDeposits(id))
        .unwrap_or(0)
}

fn set_asset_deposits(env: &Env, id: u64, val: u128) {
    env.storage()
        .instance()
        .set(&DataKey::AssetDeposits(id), &val);
}

// ----------------- main contract -----------------

#[contract]
pub struct StblRegister;

#[contractimpl]
impl StblRegister {
    pub fn __constructor(env: Env, caller: Address) {
        caller.require_auth();
        AccessControl::init_access_control(&env, &caller);
    }

    /// Initializes the STBL Register contract with protocol token addresses
    pub fn init(env: Env, admin: Address, yld: Address, usst: Address) {
        // prevent re-init
        let initialized = get_version(&env) != 0;
        if initialized {
            panic!("STBL_AlreadyInitialized");
        }

        admin.require_auth();

        AccessControl::grant_role(&env, &admin, &admin, &String::from_str(&env, REGISTER_ROLE));
        AccessControl::grant_role(&env, &admin, &admin, &String::from_str(&env, UPGRADER_ROLE));

        // tokens
        set_yld_address(&env, &yld);
        set_usst_address(&env, &usst);

        // counters and version
        set_version(&env, 1);
        set_asset_counter(&env, 0);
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

    // ---------- core / treasury / tokens ----------

    pub fn set_core(env: Env, caller: Address, core: Address) {
        AccessControl::require_role(&env, &caller, &String::from_str(&env, DEFAULT_ADMIN_ROLE));
        set_core_address(&env, &core);
        env.events().publish_event(&CoreUpdateEvent { core });
    }

    pub fn set_treasury(env: Env, caller: Address, treasury: Address) {
        AccessControl::require_role(&env, &caller, &String::from_str(&env, DEFAULT_ADMIN_ROLE));
        set_treasury_address(&env, &treasury);
        env.events()
            .publish_event(&TreasuryUpdateEvent { treasury });
    }

    // ---------- asset registration ----------

    pub fn add_asset(
        env: Env,
        caller: Address,
        name: String,
        desc: String,
        contract_type: u32,
        agg_type: bool,
    ) -> u64 {
        AccessControl::require_role(&env, &caller, &String::from_str(&env, REGISTER_ROLE));

        if name.len() == 0 {
            panic!("STBL_InvalidAssetName");
        }
        if desc.len() == 0 {
            panic!("STBL_InvalidAssetName");
        }

        let mut ctr = get_asset_counter(&env);
        ctr = ctr.wrapping_add(1);
        set_asset_counter(&env, ctr);

        let asset = AssetDefinition {
            id: ctr,
            name,
            description: desc,
            contract_type,
            is_aggregated: agg_type,
            status: AssetStatus::Initialized,
            // the rest remains default/empty for now
            cut: 0,
            limit: 0,
            token: None,
            issuer: None,
            reward_distributor: None,
            oracle: None,
            vault: None,
            deposit_fees: 0,
            withdraw_fees: 0,
            yield_fees: 0,
            insurance_fees: 0,
            duration: 0,
            yield_duration: 0,
            additional_buffer: Bytes::new(&env),
        };

        set_asset(&env, &asset);
        env.events()
            .publish_event(&AddAssetEvent { id: ctr, asset });
        ctr
    }

    pub fn setup_asset(
        env: Env,
        caller: Address,
        id: u64,
        // contract_addr, issuance_addr, dist_addr, vault_addr, oracle,
        addresses: AssetAddresses,
        cut: u128,
        limit: u128,
        fees: FeeStruct,
        duration: u64,
        yield_duration: u64,
        additional_bytes: Bytes,
    ) {
        AccessControl::require_role(&env, &caller, &String::from_str(&env, REGISTER_ROLE));

        let ctr = get_asset_counter(&env);
        if id == 0 || id > ctr {
            panic!("STBL_InvalidAssetSetup");
        }

        let mut asset = get_asset(&env, id).expect("asset not found");

        if asset.status != AssetStatus::Initialized {
            panic!("STBL_SetupAlreadyDone");
        }

        // fee checks
        let deposit_fee: u128 = fees.deposit_fee;
        let withdraw_fee: u128 = fees.withdraw_fee;
        let yield_fee: u128 = fees.yield_fee;
        let insurance_fee: u128 = fees.insurance_fee;

        if deposit_fee > FEES_CONSTANT {
            panic!("STBL_InvalidFeePercentage");
        }
        if withdraw_fee > FEES_CONSTANT {
            panic!("STBL_InvalidFeePercentage");
        }
        if yield_fee > FEES_CONSTANT {
            panic!("STBL_InvalidFeePercentage");
        }
        if insurance_fee > FEES_CONSTANT {
            panic!("STBL_InvalidFeePercentage");
        }
        if cut > FEES_CONSTANT {
            panic!("STBL_InvalidCutPercentage");
        }
        let total = deposit_fee + insurance_fee + withdraw_fee + cut;
        if total > FEES_CONSTANT {
            panic!("STBL_InvalidFeePercentage");
        }

        // duration checks
        if yield_duration > duration {
            panic!("STBL_InvalidDuration");
        }

        let contract_addr: Address = addresses.contract_addr.clone();
        let issuance_addr: Address = addresses.issuance_addr.clone();
        let dist_addr: Address = addresses.dist_addr.clone();
        let vault_addr: Address = addresses.vault_addr.clone();
        let oracle: Address = addresses.oracle.clone();

        asset.token = Some(contract_addr);
        asset.issuer = Some(issuance_addr);
        asset.reward_distributor = Some(dist_addr);
        asset.vault = Some(vault_addr);
        asset.oracle = Some(oracle);
        asset.status = AssetStatus::Enabled;
        asset.cut = cut;
        asset.limit = limit;
        asset.deposit_fees = deposit_fee;
        asset.withdraw_fees = withdraw_fee;
        asset.yield_fees = yield_fee;
        asset.insurance_fees = insurance_fee;
        asset.duration = duration;
        asset.yield_duration = yield_duration;
        asset.additional_buffer = additional_bytes;

        set_asset(&env, &asset);
        env.events()
            .publish_event(&SetupAssetEvent { id: ctr, asset });
    }

    pub fn set_cut(env: Env, caller: Address, id: u64, cut: u128) {
        AccessControl::require_role(&env, &caller, &String::from_str(&env, REGISTER_ROLE));
        let mut asset = get_asset(&env, id).expect("asset not found");

        if asset.status != AssetStatus::Enabled {
            panic!("STBL_AssetNotActive");
        }
        if cut > FEES_CONSTANT {
            panic!("STBL_InvalidCutPercentage");
        }

        let total = asset.deposit_fees + asset.withdraw_fees + asset.insurance_fees + cut;
        if total > FEES_CONSTANT {
            panic!("STBL_InvalidFeePercentage");
        }

        asset.cut = cut;
        set_asset(&env, &asset);
        env.events().publish_event(&CutUpdateEvent { id, cut });
    }

    pub fn set_limit(env: Env, caller: Address, id: u64, limit: u128) {
        AccessControl::require_role(&env, &caller, &String::from_str(&env, REGISTER_ROLE));
        let mut asset = get_asset(&env, id).expect("asset not found");

        if asset.status != AssetStatus::Enabled {
            panic!("STBL_AssetNotActive");
        }

        asset.limit = limit;
        set_asset(&env, &asset);
        env.events().publish_event(&LimitUpdateEvent { id, limit });
    }

    pub fn set_fees(
        env: Env,
        caller: Address,
        id: u64,
        deposit_fee: u128,
        withdraw_fee: u128,
        yield_fee: u128,
        insurance_fee: u128,
    ) {
        AccessControl::require_role(&env, &caller, &String::from_str(&env, REGISTER_ROLE));
        let mut asset = get_asset(&env, id).expect("asset not found");

        if asset.status != AssetStatus::Enabled {
            panic!("STBL_AssetNotActive");
        }

        if deposit_fee > FEES_CONSTANT
            || withdraw_fee > FEES_CONSTANT
            || yield_fee > FEES_CONSTANT
            || insurance_fee > FEES_CONSTANT
        {
            panic!("STBL_InvalidFeePercentage");
        }

        let total = deposit_fee + insurance_fee + withdraw_fee + asset.cut;
        if total > FEES_CONSTANT {
            panic!("STBL_InvalidFeePercentage");
        }

        asset.deposit_fees = deposit_fee;
        asset.withdraw_fees = withdraw_fee;
        asset.yield_fees = yield_fee;
        asset.insurance_fees = insurance_fee;

        set_asset(&env, &asset);
        env.events().publish_event(&FeeUpdateEvent {
            id,
            deposit_fee,
            insurance_fee,
            withdraw_fee,
            yield_fee,
        });
    }

    pub fn set_durations(env: Env, caller: Address, id: u64, duration: u64, yield_duration: u64) {
        AccessControl::require_role(&env, &caller, &String::from_str(&env, REGISTER_ROLE));
        let mut asset = get_asset(&env, id).expect("asset not found");

        if asset.status != AssetStatus::Enabled {
            panic!("STBL_AssetNotActive");
        }
        if yield_duration > duration {
            panic!("STBL_InvalidDuration");
        }

        asset.duration = duration;
        asset.yield_duration = yield_duration;
        set_asset(&env, &asset);
        env.events().publish_event(&DurationUpdateEvent {
            id,
            duration,
            yield_duration,
        });
    }

    pub fn set_additional_buffer(env: Env, caller: Address, id: u64, data: Bytes) {
        AccessControl::require_role(&env, &caller, &String::from_str(&env, REGISTER_ROLE));
        let mut asset = get_asset(&env, id).expect("asset not found");

        if asset.status != AssetStatus::Enabled {
            panic!("STBL_AssetNotActive");
        }

        asset.additional_buffer = data.clone();
        set_asset(&env, &asset);

        env.events()
            .publish_event(&AdditionalBufferUpdateEvent { id, data });
    }

    pub fn set_oracle(env: Env, caller: Address, id: u64, oracle: Address) {
        AccessControl::require_role(&env, &caller, &String::from_str(&env, REGISTER_ROLE));
        let mut asset = get_asset(&env, id).expect("asset not found");

        if asset.status != AssetStatus::Enabled {
            panic!("STBL_AssetNotActive");
        }

        asset.oracle = Some(oracle.clone());
        set_asset(&env, &asset);
        env.events()
            .publish_event(&OracleUpdateEvent { id, oracle });
    }

    pub fn disable_asset(env: Env, caller: Address, id: u64) {
        AccessControl::require_role(&env, &caller, &String::from_str(&env, REGISTER_ROLE));
        let mut asset = get_asset(&env, id).expect("asset not found");

        if asset.status != AssetStatus::Enabled {
            panic!("STBL_AssetNotActive");
        }

        asset.status = AssetStatus::Disabled;
        set_asset(&env, &asset);
        env.events().publish_event(&AssetStateUpdateEvent {
            id,
            state: asset.status,
        });
    }

    pub fn enable_asset(env: Env, caller: Address, id: u64) {
        AccessControl::require_role(&env, &caller, &String::from_str(&env, REGISTER_ROLE));
        let mut asset = get_asset(&env, id).expect("asset not found");

        if asset.status != AssetStatus::Disabled {
            panic!("STBL_AssetNotActive");
        }

        asset.status = AssetStatus::Enabled;
        set_asset(&env, &asset);
        env.events().publish_event(&AssetStateUpdateEvent {
            id,
            state: asset.status,
        });
    }

    pub fn emergency_stop_asset(env: Env, caller: Address, id: u64) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, REGISTER_ROLE));
        let mut asset = get_asset(&env, id).expect("asset not found");

        match asset.status {
            AssetStatus::Enabled | AssetStatus::Disabled => {}
            _ => panic!("STBL_AssetNotActive"),
        }

        asset.status = AssetStatus::EmergencyStop;
        set_asset(&env, &asset);
        env.events().publish_event(&AssetStateUpdateEvent {
            id,
            state: asset.status,
        });
    }

    // ---------- deposits: Core-only ----------

    pub fn increment_asset_deposits(env: Env, caller: Address, id: u64, amount: u128) {
        let core = get_core_address(&env);
        if &core != &caller {
            panic!("STBL_UnauthorizedCaller");
        }
        caller.require_auth();

        let current = get_asset_deposits(&env, id);
        set_asset_deposits(&env, id, current + amount);
        env.events()
            .publish_event(&AssetDepositIncrementEvent { id, amount });
    }

    pub fn decrement_asset_deposits(env: Env, caller: Address, id: u64, amount: u128) {
        let core = get_core_address(&env);
        if &core != &caller {
            panic!("STBL_UnauthorizedCaller");
        }
        caller.require_auth();

        let current = get_asset_deposits(&env, id);
        set_asset_deposits(&env, id, current - amount);
        env.events()
            .publish_event(&AssetDepositDecrementEvent { id, amount });
    }

    // ---------- views ----------

    pub fn fetch_asset_data(env: Env, id: u64) -> Option<AssetDefinition> {
        get_asset(&env, id)
    }

    pub fn fetch_usst_token(env: Env) -> Address {
        get_usst_address(&env)
    }

    pub fn fetch_yld_token(env: Env) -> Address {
        get_yld_address(&env)
    }

    pub fn fetch_core(env: Env) -> Address {
        get_core_address(&env)
    }

    pub fn fetch_treasury(env: Env) -> Address {
        get_treasury_address(&env)
    }

    pub fn fetch_counter(env: Env) -> u64 {
        get_asset_counter(&env)
    }

    pub fn fetch_deposits(env: Env, asset_id: u64) -> u128 {
        get_asset_deposits(&env, asset_id)
    }

    pub fn is_deposit_limit_reached(env: Env, asset_id: u64, amount: u128) -> bool {
        let total = get_asset_deposits(&env, asset_id);
        let asset = get_asset(&env, asset_id).expect("asset not found");
        total + amount > asset.limit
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

#[cfg(feature = "test-contract")]
mod test;
