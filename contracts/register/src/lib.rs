#![no_std]
use soroban_sdk::{
    contract, contractimpl, contracttype, panic_with_error, Address, Bytes, BytesN, Env, String,
    Vec,
};
use stbl_core_interfaces::register::StblRegisterTrait;

use crate::{
    errors::CustomContractError,
    events::{
        AddAssetEvent, AdditionalBufferUpdateEvent, AssetDepositDecrementEvent,
        AssetDepositIncrementEvent, AssetStateUpdateEvent, ContractUpgradedEvent, CoreUpdateEvent,
        CutUpdateEvent, DurationUpdateEvent, FeeUpdateEvent, LimitUpdateEvent, OracleUpdateEvent,
        SetupAssetEvent, TreasuryUpdateEvent,
    },
};
use access_control::{impl_access_control_for, AccessControl};
use stbl_core_interfaces::usst_token::UsstTokenClient;
use stbl_core_types::{
    asset_definition::{AssetDefinition, AssetStatus, AssetType, ContractType, FEES_CONSTANT},
    decimal_converter::DecimalConverter,
    utils::{touch_instance, touch_persistent},
    DEFAULT_ADMIN_ROLE, REGISTER_ROLE, UPGRADER_ROLE,
};

pub(crate) mod errors;
pub mod events;
pub mod utils;

/// Internal storage keys
#[derive(Clone)]
#[contracttype]
pub enum DataKey {
    AssetCounter,
    USST,
    YLD,
    Core,
    Treasury,
    Asset(u64),
    AssetDeposits(u64),
}

// ---------- small helpers for storage ----------

fn get_asset_counter(env: &Env) -> u64 {
    let key = DataKey::AssetCounter;
    match env.storage().instance().get(&key) {
        Some(value) => {
            touch_instance(&env);
            value
        }
        None => 0,
    }
}

fn set_asset_counter(env: &Env, ctr: u64) {
    let key = DataKey::AssetCounter;
    env.storage().instance().set(&key, &ctr);
    touch_instance(&env);
}

fn get_yld_address(env: &Env) -> Address {
    let key = DataKey::YLD;
    touch_instance(&env);
    env.storage().instance().get(&key).unwrap()
}

fn set_yld_address(env: &Env, address: &Address) {
    let key = DataKey::YLD;
    env.storage().instance().set(&key, address);
    touch_instance(&env);
}

fn get_usst_address(env: &Env) -> Address {
    let key = DataKey::USST;
    touch_instance(&env);
    env.storage().instance().get(&key).unwrap()
}

fn set_usst_address(env: &Env, address: &Address) {
    let key = DataKey::USST;
    env.storage().instance().set(&key, address);
    touch_instance(&env);
}

fn get_core_address(env: &Env) -> Address {
    let key = DataKey::Core;
    touch_instance(&env);
    env.storage().instance().get(&key).unwrap()
}

fn set_core_address(env: &Env, address: &Address) {
    let key = DataKey::Core;
    env.storage().instance().set(&key, address);
    touch_instance(&env);
}

fn get_treasury_address(env: &Env) -> Address {
    let key = DataKey::Treasury;
    touch_instance(&env);
    env.storage().instance().get(&key).unwrap()
}

fn set_treasury_address(env: &Env, address: &Address) {
    let key = DataKey::Treasury;
    env.storage().instance().set(&key, address);
    touch_instance(&env);
}

fn get_asset(env: &Env, id: u64) -> Option<AssetDefinition> {
    let key = DataKey::Asset(id);
    match env.storage().persistent().get(&key) {
        Some(value) => {
            touch_persistent(&env, &key);
            Some(value)
        }
        None => None,
    }
}

fn set_asset(env: &Env, asset: &AssetDefinition) {
    let key = DataKey::Asset(asset.id);
    env.storage().persistent().set(&key, asset);
    touch_persistent(&env, &key);
}

fn get_asset_deposits(env: &Env, id: u64) -> u128 {
    let key = DataKey::AssetDeposits(id);
    match env.storage().persistent().get(&DataKey::AssetDeposits(id)) {
        Some(value) => {
            touch_persistent(&env, &key);
            value
        }
        None => 0,
    }
}

fn set_asset_deposits(env: &Env, id: u64, val: u128) {
    let key = DataKey::AssetDeposits(id);
    env.storage().persistent().set(&key, &val);
    touch_persistent(&env, &key);
}

// ----------------- main contract -----------------

const CONTRACT_NAME: &str = "STBL_REGISTRY";
// 1_00_00 => (major, minor, patch)
const CONTRACT_VERSION: u32 = 10002;
#[contract]
pub struct StblRegister;

#[contractimpl]
impl StblRegister {}

#[contractimpl]
impl StblRegisterTrait for StblRegister {
    fn __constructor(env: Env, caller: Address, yld: Address, usst: Address) {
        caller.require_auth();
        AccessControl::init_access_control(&env, &caller);
        AccessControl::_grant_role(&env, &caller, &String::from_str(&env, REGISTER_ROLE));
        AccessControl::_grant_role(&env, &caller, &String::from_str(&env, UPGRADER_ROLE));

        // addresses
        set_yld_address(&env, &yld);
        set_usst_address(&env, &usst);

        // counters
        set_asset_counter(&env, 0);
    }

    /// Authorizes contract upgrades and increments version counter
    fn upgrade(env: Env, caller: Address, new_wasm_hash: BytesN<32>) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, UPGRADER_ROLE));

        env.deployer()
            .update_current_contract_wasm(new_wasm_hash.clone());

        env.events().publish_event(&ContractUpgradedEvent {
            new_impl: new_wasm_hash,
        });
    }

    // ---------- core / treasury / tokens ----------

    fn set_core(env: Env, caller: Address, core: Address) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, DEFAULT_ADMIN_ROLE));
        set_core_address(&env, &core);
        env.events().publish_event(&CoreUpdateEvent { core });
    }

    fn set_treasury(env: Env, caller: Address, treasury: Address) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, DEFAULT_ADMIN_ROLE));
        set_treasury_address(&env, &treasury);
        env.events()
            .publish_event(&TreasuryUpdateEvent { treasury });
    }

    // ---------- asset registration ----------

    fn add_asset(
        env: Env,
        caller: Address,
        name: String,
        desc: String,
        asset_type: u32,
        contract_type: u32,
        agg_type: bool,
    ) -> u64 {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, REGISTER_ROLE));

        if name.len() == 0 {
            panic_with_error!(&env, CustomContractError::InvalidAssetName);
        }
        if desc.len() == 0 {
            panic_with_error!(&env, CustomContractError::InvalidAssetDescription);
        }

        let mut ctr = get_asset_counter(&env);
        ctr = ctr.wrapping_add(1);
        set_asset_counter(&env, ctr);

        let self_addr: Address = env.current_contract_address();
        let asset = AssetDefinition {
            id: ctr,
            name,
            description: desc,
            asset_type: AssetType::from_code(asset_type),
            contract_type: ContractType::from_code(contract_type),
            is_aggregated: agg_type,
            status: AssetStatus::Initialized,
            decimals: 0,
            // the rest remains default/empty for now
            cut: 0,
            limit: 0,
            min_deposit_amount: 0,
            token: self_addr.clone(),
            issuer: self_addr.clone(),
            reward_distributor: self_addr.clone(),
            oracle: self_addr.clone(),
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

    fn setup_asset(
        env: Env,
        caller: Address,
        id: u64,
        // token_addr, issuance_addr, dist_addr, oracle,
        addresses: Vec<Address>,
        cut: u128,
        limit: u128,
        // deposit_fee, withdraw_fee, yield_fee, insurance_fee
        fees: Vec<u128>,
        duration: u64,
        yield_duration: u64,
        additional_bytes: Bytes,
    ) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, REGISTER_ROLE));

        let mut asset: AssetDefinition = match get_asset(&env, id) {
            Some(asset) => asset,
            None => panic_with_error!(&env, CustomContractError::AssetNotFound),
        };

        if asset.status != AssetStatus::Initialized {
            panic_with_error!(&env, CustomContractError::SetupAlreadyDone);
        }

        // fee checks
        if fees.len() != 4 {
            panic_with_error!(&env, CustomContractError::InvalidFeesArrayLength);
        }
        let deposit_fee: u128 = fees.get(0).unwrap();
        let withdraw_fee: u128 = fees.get(1).unwrap();
        let yield_fee: u128 = fees.get(2).unwrap();
        let insurance_fee: u128 = fees.get(3).unwrap();

        if deposit_fee > FEES_CONSTANT {
            panic_with_error!(&env, CustomContractError::InvalidFeePercentage);
        }
        if withdraw_fee > FEES_CONSTANT {
            panic_with_error!(&env, CustomContractError::InvalidFeePercentage);
        }
        if yield_fee > FEES_CONSTANT {
            panic_with_error!(&env, CustomContractError::InvalidFeePercentage);
        }
        if insurance_fee > FEES_CONSTANT {
            panic_with_error!(&env, CustomContractError::InvalidFeePercentage);
        }
        if cut > FEES_CONSTANT {
            panic_with_error!(&env, CustomContractError::InvalidFeePercentage);
        }
        let total = deposit_fee + insurance_fee + withdraw_fee + cut;
        if total > FEES_CONSTANT {
            panic_with_error!(&env, CustomContractError::InvalidFeePercentage);
        }

        // duration checks
        if yield_duration > duration {
            panic_with_error!(&env, CustomContractError::InvalidDuration);
        }

        if addresses.len() != 4 {
            panic_with_error!(&env, CustomContractError::InvalidAddressesArrayLength);
        }
        let token_addr: Address = addresses.get(0).clone().unwrap();
        let issuance_addr: Address = addresses.get(1).clone().unwrap();
        let dist_addr: Address = addresses.get(2).clone().unwrap();
        let oracle: Address = addresses.get(3).clone().unwrap();

        let self_addr: Address = env.current_contract_address();
        if token_addr == self_addr
            || issuance_addr == self_addr
            || dist_addr == self_addr
            || oracle == self_addr
        {
            panic_with_error!(&env, CustomContractError::InvalidAddress);
        }
        let min_deposit_amount = 1;
        if min_deposit_amount >= limit {
            panic_with_error!(&env, CustomContractError::InvalidLimitConfig);
        }

        if asset.asset_type == AssetType::ERC20 {
            let token_client = UsstTokenClient::new(&env, &token_addr);
            let decimals = token_client.decimals();
            asset.decimals = decimals;
        }
        asset.token = token_addr;
        asset.issuer = issuance_addr;
        asset.reward_distributor = dist_addr;
        asset.oracle = oracle;
        asset.status = AssetStatus::Enabled;
        asset.cut = cut;
        asset.limit = limit;
        asset.min_deposit_amount = min_deposit_amount;
        asset.deposit_fees = deposit_fee;
        asset.withdraw_fees = withdraw_fee;
        asset.yield_fees = yield_fee;
        asset.insurance_fees = insurance_fee;
        asset.duration = duration;
        asset.yield_duration = yield_duration;
        asset.additional_buffer = additional_bytes;

        set_asset(&env, &asset);
        env.events().publish_event(&SetupAssetEvent { id, asset });
    }

    fn set_cut(env: Env, caller: Address, id: u64, cut: u128) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, REGISTER_ROLE));
        let mut asset: AssetDefinition = match get_asset(&env, id) {
            Some(asset) => asset,
            None => panic_with_error!(&env, CustomContractError::AssetNotFound),
        };

        if asset.status != AssetStatus::Enabled {
            panic_with_error!(&env, CustomContractError::AssetNotEnabled);
        }
        if cut > FEES_CONSTANT {
            panic_with_error!(&env, CustomContractError::InvalidFeePercentage);
        }

        let total = asset.deposit_fees + asset.withdraw_fees + asset.insurance_fees + cut;
        if total > FEES_CONSTANT {
            panic_with_error!(&env, CustomContractError::InvalidFeePercentage);
        }

        asset.cut = cut;
        set_asset(&env, &asset);
        env.events().publish_event(&CutUpdateEvent { id, cut });
    }

    fn set_limits(env: Env, caller: Address, id: u64, limit: u128, min_deposit_amount: u128) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, REGISTER_ROLE));
        let mut asset: AssetDefinition = match get_asset(&env, id) {
            Some(asset) => asset,
            None => panic_with_error!(&env, CustomContractError::AssetNotFound),
        };

        if asset.status != AssetStatus::Enabled {
            panic_with_error!(&env, CustomContractError::AssetNotEnabled);
        }

        if limit == 0 || min_deposit_amount >= limit {
            panic_with_error!(&env, CustomContractError::InvalidLimitConfig);
        }

        asset.limit = limit;
        asset.min_deposit_amount = min_deposit_amount;
        set_asset(&env, &asset);
        env.events().publish_event(&LimitUpdateEvent { id, limit });
    }

    fn set_fees(
        env: Env,
        caller: Address,
        id: u64,
        deposit_fee: u128,
        withdraw_fee: u128,
        yield_fee: u128,
        insurance_fee: u128,
    ) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, REGISTER_ROLE));
        let mut asset: AssetDefinition = match get_asset(&env, id) {
            Some(asset) => asset,
            None => panic_with_error!(&env, CustomContractError::AssetNotFound),
        };

        if asset.status != AssetStatus::Enabled {
            panic_with_error!(&env, CustomContractError::AssetNotEnabled);
        }

        if deposit_fee > FEES_CONSTANT
            || withdraw_fee > FEES_CONSTANT
            || yield_fee > FEES_CONSTANT
            || insurance_fee > FEES_CONSTANT
        {
            panic_with_error!(&env, CustomContractError::InvalidFeePercentage);
        }

        let total = deposit_fee + insurance_fee + withdraw_fee + asset.cut;
        if total > FEES_CONSTANT {
            panic_with_error!(&env, CustomContractError::InvalidFeePercentage);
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

    fn set_durations(env: Env, caller: Address, id: u64, duration: u64, yield_duration: u64) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, REGISTER_ROLE));
        let mut asset = match get_asset(&env, id) {
            Some(asset) => asset,
            None => panic_with_error!(&env, CustomContractError::AssetNotFound),
        };

        if asset.status != AssetStatus::Enabled {
            panic_with_error!(&env, CustomContractError::AssetNotEnabled);
        }
        if yield_duration > duration {
            panic_with_error!(&env, CustomContractError::InvalidDuration);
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

    fn set_additional_buffer(env: Env, caller: Address, id: u64, data: Bytes) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, REGISTER_ROLE));
        let mut asset: AssetDefinition = match get_asset(&env, id) {
            Some(asset) => asset,
            None => panic_with_error!(&env, CustomContractError::AssetNotFound),
        };

        if asset.status != AssetStatus::Enabled {
            panic_with_error!(&env, CustomContractError::AssetNotEnabled);
        }

        asset.additional_buffer = data.clone();
        set_asset(&env, &asset);

        env.events()
            .publish_event(&AdditionalBufferUpdateEvent { id, data });
    }

    fn set_oracle(env: Env, caller: Address, id: u64, oracle: Address) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, REGISTER_ROLE));
        let mut asset: AssetDefinition = match get_asset(&env, id) {
            Some(asset) => asset,
            None => panic_with_error!(&env, CustomContractError::AssetNotFound),
        };

        if asset.status != AssetStatus::Enabled {
            panic_with_error!(&env, CustomContractError::AssetNotEnabled);
        }

        asset.oracle = oracle.clone();
        set_asset(&env, &asset);
        env.events()
            .publish_event(&OracleUpdateEvent { id, oracle });
    }

    fn disable_asset(env: Env, caller: Address, id: u64) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, REGISTER_ROLE));
        let mut asset: AssetDefinition = match get_asset(&env, id) {
            Some(asset) => asset,
            None => panic_with_error!(&env, CustomContractError::AssetNotFound),
        };

        if asset.status != AssetStatus::Enabled {
            panic_with_error!(&env, CustomContractError::AssetNotEnabled);
        }

        asset.status = AssetStatus::Disabled;
        set_asset(&env, &asset);
        env.events().publish_event(&AssetStateUpdateEvent {
            id,
            state: asset.status,
        });
    }

    fn enable_asset(env: Env, caller: Address, id: u64) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, REGISTER_ROLE));
        let mut asset: AssetDefinition = match get_asset(&env, id) {
            Some(asset) => asset,
            None => panic_with_error!(&env, CustomContractError::AssetNotFound),
        };

        if asset.status != AssetStatus::Disabled {
            panic_with_error!(&env, CustomContractError::AssetNotDisabled);
        }

        asset.status = AssetStatus::Enabled;
        set_asset(&env, &asset);
        env.events().publish_event(&AssetStateUpdateEvent {
            id,
            state: asset.status,
        });
    }

    fn emergency_stop_asset(env: Env, caller: Address, id: u64) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, REGISTER_ROLE));
        let mut asset: AssetDefinition = match get_asset(&env, id) {
            Some(asset) => asset,
            None => panic_with_error!(&env, CustomContractError::AssetNotFound),
        };

        match asset.status {
            AssetStatus::Enabled | AssetStatus::Disabled => {}
            _ => panic_with_error!(&env, CustomContractError::AssetNotActive),
        }

        asset.status = AssetStatus::EmergencyStop;
        set_asset(&env, &asset);
        env.events().publish_event(&AssetStateUpdateEvent {
            id,
            state: asset.status,
        });
    }

    // ---------- deposits: Core-only ----------

    fn increment_asset_deposits(env: Env, caller: Address, id: u64, amount: u128) {
        let core = get_core_address(&env);
        if &core != &caller {
            panic_with_error!(&env, CustomContractError::UnauthorizedCaller);
        }
        caller.require_auth();

        let current = get_asset_deposits(&env, id);
        let updated: u128 = DecimalConverter::add_u128(&env, current, amount);
        set_asset_deposits(&env, id, updated);
        env.events()
            .publish_event(&AssetDepositIncrementEvent { id, amount });
    }

    fn decrement_asset_deposits(env: Env, caller: Address, id: u64, amount: u128) {
        let core = get_core_address(&env);
        if &core != &caller {
            panic_with_error!(&env, CustomContractError::UnauthorizedCaller);
        }
        caller.require_auth();

        let current = get_asset_deposits(&env, id);
        let updated: u128 = DecimalConverter::subtract_u128(&env, current, amount);
        set_asset_deposits(&env, id, updated);
        env.events()
            .publish_event(&AssetDepositDecrementEvent { id, amount });
    }

    // ---------- views ----------

    fn get_contract_version(env: Env) -> (String, u32) {
        (String::from_str(&env, CONTRACT_NAME), CONTRACT_VERSION)
    }

    fn fetch_asset_data(env: Env, id: u64) -> Option<AssetDefinition> {
        get_asset(&env, id)
    }

    fn fetch_usst_token(env: Env) -> Address {
        get_usst_address(&env)
    }

    fn fetch_yld_token(env: Env) -> Address {
        get_yld_address(&env)
    }

    fn fetch_core(env: Env) -> Address {
        get_core_address(&env)
    }

    fn fetch_treasury(env: Env) -> Address {
        get_treasury_address(&env)
    }

    fn fetch_counter(env: Env) -> u64 {
        get_asset_counter(&env)
    }

    fn fetch_deposits(env: Env, asset_id: u64) -> u128 {
        get_asset_deposits(&env, asset_id)
    }

    fn is_deposit_limit_reached(env: Env, asset_id: u64, amount: u128) -> bool {
        let current = get_asset_deposits(&env, asset_id);
        let asset: AssetDefinition = match get_asset(&env, asset_id) {
            Some(asset) => asset,
            None => panic_with_error!(&env, CustomContractError::AssetNotFound),
        };
        DecimalConverter::add_u128(&env, current, amount) > asset.limit
    }
}

impl_access_control_for!(StblRegister);

#[cfg(feature = "test-contract")]
mod test;
