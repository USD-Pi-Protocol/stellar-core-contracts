#![no_std]
use soroban_sdk::{
    contract, contractimpl, contracttype, panic_with_error, Address, BytesN, Env, String, U256,
};

use crate::events::ExcessRewardsWithdrawnEvent;
use crate::{
    errors::CustomContractError,
    events::{
        ContractUpgradedEvent, RewardClaimedEvent, RewardDistributedEvent, StakingBlockedEvent,
        StakingDisabledEvent, StakingEnabledEvent, StakingUnblockedEvent,
    },
};
use access_control::{impl_access_control_for, AccessControl};
use stbl_core_interfaces::{
    access_control::AccessControlClient, register::StblRegisterClient, usst_token::UsstTokenClient,
    yield_distributor::YieldDistributorTrait, yld_token::YldTokenClient,
};
use stbl_core_types::{
    asset_definition::{AssetDefinition, StakingStruct, YLDMetadata},
    decimal_converter::DecimalConverter,
    utils::{touch_instance, touch_persistent},
    DEFAULT_ADMIN_ROLE, UPGRADER_ROLE,
};

pub(crate) mod errors;
pub mod events;

pub mod utils;

/// Internal storage keys
#[derive(Clone)]
#[contracttype]
pub enum DataKey {
    Version,
    Registry,
    AssetId,
    PreviousDistribution,
    TotalSupply,
    RewardIndex,
    StakingData(u64), // token id -> staking struct
    BlockedSupply,    // sum of balances of blocked token ids (excluded from TotalSupply)
}

const MULTIPLIER: u128 = 1_000_000_000_000_000_000u128; // 1e18

// ---------- small helpers for storage ----------

fn get_version(env: &Env) -> u64 {
    let key = DataKey::Version;
    touch_instance(env);
    env.storage().instance().get(&key).unwrap_or(0)
}

fn set_version(env: &Env, version: u64) {
    let key = DataKey::Version;
    env.storage().instance().set(&key, &version);
    touch_instance(env);
}

fn get_registry(env: &Env) -> Address {
    let key = DataKey::Registry;
    touch_instance(env);
    env.storage().instance().get(&key).unwrap()
}

fn set_registry(env: &Env, address: &Address) {
    let key = DataKey::Registry;
    env.storage().instance().set(&key, address);
    touch_instance(env);
}

fn get_asset_id(env: &Env) -> u64 {
    let key = DataKey::AssetId;
    touch_instance(env);
    env.storage().instance().get(&key).unwrap()
}

fn set_asset_id(env: &Env, asset_id: u64) {
    let key = DataKey::AssetId;
    env.storage().instance().set(&key, &asset_id);
    touch_instance(env);
}

fn get_previous_distribution(env: &Env) -> u64 {
    let key = DataKey::PreviousDistribution;
    match env.storage().instance().get(&key) {
        Some(value) => {
            touch_instance(env);
            value
        }
        None => 0,
    }
}

fn set_previous_distribution(env: &Env, new_timestamp: u64) {
    let key = DataKey::PreviousDistribution;
    env.storage().instance().set(&key, &new_timestamp);
    touch_instance(env);
}

fn get_total_supply(env: &Env) -> u128 {
    let key = DataKey::TotalSupply;
    touch_instance(env);
    env.storage().instance().get(&key).unwrap()
}

fn set_total_supply(env: &Env, new_total_supply: u128) {
    let key = DataKey::TotalSupply;
    env.storage().instance().set(&key, &new_total_supply);
    touch_instance(env);
}

fn get_reward_index(env: &Env) -> u128 {
    let key = DataKey::RewardIndex;
    touch_instance(env);
    env.storage().instance().get(&key).unwrap()
}

fn set_reward_index(env: &Env, reward_index: u128) {
    let key = DataKey::RewardIndex;
    env.storage().instance().set(&key, &reward_index);
    touch_instance(env);
}

fn get_blocked_supply(env: &Env) -> u128 {
    let key = DataKey::BlockedSupply;
    touch_instance(env);
    env.storage().instance().get(&key).unwrap_or(0)
}

fn set_blocked_supply(env: &Env, value: u128) {
    let key = DataKey::BlockedSupply;
    env.storage().instance().set(&key, &value);
    touch_instance(env);
}

fn get_staking_data(env: &Env, token_id: u64) -> StakingStruct {
    let key = DataKey::StakingData(token_id);
    match env.storage().persistent().get(&key) {
        Some(value) => {
            touch_persistent(&env, &key);
            value
        }
        None => StakingStruct {
            balance: 0u128,
            reward_index: 0u128,
            earned: 0u128,
            is_active: true,
        },
    }
}

fn set_staking_data(env: &Env, token_id: u64, data: &StakingStruct) {
    let key = DataKey::StakingData(token_id);
    env.storage().persistent().set(&key, data);
    touch_persistent(&env, &key);
}

// ----------------- main contract -----------------

#[contract]
pub struct AssetYieldDistributor;

#[contractimpl]
impl AssetYieldDistributor {
    pub fn __constructor(env: Env, caller: Address, registry: Address, asset_id: u64) {
        caller.require_auth();
        AccessControl::init_access_control(&env, &caller);

        set_version(&env, 1);
        set_registry(&env, &registry);
        set_asset_id(&env, asset_id);
        let now = env.ledger().timestamp();
        set_previous_distribution(&env, now);
        set_total_supply(&env, 0);
        set_reward_index(&env, 0);
    }

    /// Explicit upgrade, using registry’s AccessControl for UPGRADER_ROLE
    pub fn upgrade(env: Env, caller: Address, new_wasm_hash: BytesN<32>) {
        caller.require_auth();
        let registry = get_registry(&env);
        let reg = AccessControlClient::new(&env, &registry);

        let role = String::from_str(&env, UPGRADER_ROLE);
        if !reg.has_role(&caller, &role) {
            panic_with_error!(&env, CustomContractError::UnauthorizedCaller);
        }

        let ver = get_version(&env);
        set_version(&env, ver + 1);

        env.deployer()
            .update_current_contract_wasm(new_wasm_hash.clone());

        env.events().publish_event(&ContractUpgradedEvent {
            new_impl: new_wasm_hash,
        });
    }

    // ---------- is_setup_done modifier ----------
    fn fetch_asset_data(env: &Env) -> AssetDefinition {
        let asset_id: u64 = get_asset_id(env);
        let registry: Address = get_registry(env);
        let stbl_register_client = StblRegisterClient::new(&env, &registry);
        let asset_data_raw: Option<AssetDefinition> =
            stbl_register_client.fetch_asset_data(&asset_id);

        if asset_data_raw.is_none() {
            panic_with_error!(&env, CustomContractError::AssetNotFound);
        }
        let asset_data: AssetDefinition = asset_data_raw.unwrap();
        if !asset_data.is_active() {
            panic_with_error!(&env, CustomContractError::AssetNotActive);
        }
        asset_data
    }

    fn assert_issuer(env: &Env, caller: &Address) -> AssetDefinition {
        let asset_data: AssetDefinition = Self::fetch_asset_data(env);
        if !asset_data.is_issuer(caller) {
            panic_with_error!(&env, CustomContractError::UnauthorizedCaller);
        }
        asset_data
    }

    fn fetch_yld_token(env: &Env) -> Address {
        let registry: Address = get_registry(env);
        let stbl_register_client = StblRegisterClient::new(&env, &registry);
        let yld_token: Address = stbl_register_client.fetch_yld_token();

        yld_token
    }

    fn yld_owner_of(env: &Env, yld_token: &Address, id: u32) -> Address {
        let yld_token_client = YldTokenClient::new(&env, yld_token);
        let owner: Address = yld_token_client.owner_of(&id);

        owner
    }

    fn fetch_yld_metadata(env: &Env, yld_token: &Address, id: u32) -> YLDMetadata {
        let yld_token_client = YldTokenClient::new(&env, yld_token);
        let metadata: Option<YLDMetadata> = yld_token_client.get_nft_data(&id);
        if metadata.is_none() {
            panic_with_error!(&env, CustomContractError::YldMetadataNotFound);
        }
        let metadata: YLDMetadata = metadata.unwrap();
        if !metadata.is_valid() {
            panic_with_error!(&env, CustomContractError::YldDisabled);
        }
        metadata
    }

    fn _calculate_pending_rewards(env: &Env, id: u64) -> u128 {
        let st = get_staking_data(&env, id);
        let rindex = get_reward_index(&env);
        // Blocked positions are excluded from TotalSupply, so they must not
        // accrue anything from reward index growth while blocked.
        if st.balance == 0 || !st.is_active {
            return 0u128;
        }
        // (balance * (rewardIndex - st.reward_index)) / MULTIPLIER
        let diff: U256 = U256::from_u128(env, rindex).sub(&U256::from_u128(env, st.reward_index));
        let pending: U256 = U256::from_u128(env, st.balance)
            .mul(&diff)
            .div(&U256::from_u128(env, MULTIPLIER));
        pending.to_u128().unwrap()
    }

    fn _update_rewards(env: &Env, mut staking_struct: StakingStruct, id: u64) -> StakingStruct {
        let pending = Self::_calculate_pending_rewards(&env, id);
        staking_struct.earned = staking_struct
            .earned
            .checked_add(pending)
            .expect("earned overflow");
        // update reward_index to current
        let rindex = get_reward_index(&env);
        staking_struct.reward_index = rindex;
        staking_struct
    }
}

#[contractimpl]
impl YieldDistributorTrait for AssetYieldDistributor {
    fn version(env: Env) -> u64 {
        get_version(&env)
    }

    fn distribute_reward(env: Env, caller: Address, reward: u128) {
        caller.require_auth();
        let asset: AssetDefinition = Self::fetch_asset_data(&env);

        let previous_distribution_timestamp = get_previous_distribution(&env);
        let now = env.ledger().timestamp();
        // revert if not enough time
        if previous_distribution_timestamp + asset.yield_duration >= now {
            panic_with_error!(&env, CustomContractError::YldYieldDurationNotReached);
        }

        if !asset.is_issuer(&caller) {
            panic_with_error!(&env, CustomContractError::UnauthorizedCaller);
        }

        let token_client = UsstTokenClient::new(&env, &asset.token);
        let _: () = token_client.transfer_from(
            &env.current_contract_address(),
            &caller,
            &env.current_contract_address(),
            &(DecimalConverter::convert_to_i128(&env, reward)),
        );
        // rewardIndex update:
        let current_total_supply = get_total_supply(&env);
        if current_total_supply == 0 {
            set_previous_distribution(&env, now);
            env.events()
                .publish_event(&RewardDistributedEvent { amount: reward });
            return;
        }

        let mut reward_index = get_reward_index(&env);

        let reward_index_delta: U256 = U256::from_u128(&env, reward)
            .mul(&U256::from_u128(&env, MULTIPLIER))
            .div(&U256::from_u128(&env, current_total_supply));

        reward_index = reward_index
            .checked_add(reward_index_delta.to_u128().unwrap())
            .expect("reward index add overflow");
        set_reward_index(&env, reward_index);
        set_previous_distribution(&env, now);

        env.events()
            .publish_event(&RewardDistributedEvent { amount: reward });
    }

    fn calculate_rewards_earned(env: Env, id: u64) -> u128 {
        let st = get_staking_data(&env, id);
        let pending = Self::_calculate_pending_rewards(&env, id);
        st.earned.checked_add(pending).unwrap_or(st.earned)
    }

    fn enable_staking(env: Env, caller: Address, id: u64, value: u128) {
        caller.require_auth();
        let _asset: AssetDefinition = Self::assert_issuer(&env, &caller);

        // update pending earned and reward index
        let staking_struct = get_staking_data(&env, id);
        let mut staking_struct: StakingStruct = Self::_update_rewards(&env, staking_struct, id);

        // update balance and total supply
        staking_struct.balance = staking_struct
            .balance
            .checked_add(value)
            .expect("balance overflow");
        if staking_struct.is_active {
            let total = get_total_supply(&env);
            set_total_supply(&env, total.checked_add(value).expect("total overflow"));
        } else {
            let blocked = get_blocked_supply(&env);
            set_blocked_supply(&env, blocked.checked_add(value).expect("blocked overflow"));
        }
        set_staking_data(&env, id, &staking_struct);

        env.events().publish_event(&StakingEnabledEvent {
            id: id,
            amount: value,
        });
    }

    fn disable_staking(env: Env, caller: Address, id: u64, value: u128) {
        caller.require_auth();
        let _asset: AssetDefinition = Self::assert_issuer(&env, &caller);

        let staking_struct = get_staking_data(&env, id);
        let mut staking_struct: StakingStruct = Self::_update_rewards(&env, staking_struct, id);

        if staking_struct.earned != 0 {
            panic_with_error!(&env, CustomContractError::UnclaimedRewardsExist);
        }
        // decrement balance & total supply
        if value > staking_struct.balance {
            panic_with_error!(&env, CustomContractError::VaultBalanceLow);
        }
        staking_struct.balance = staking_struct
            .balance
            .checked_sub(value)
            .expect("underflow");
        if staking_struct.is_active {
            let total = get_total_supply(&env);
            set_total_supply(&env, total.checked_sub(value).expect("underflow"));
        } else {
            let blocked = get_blocked_supply(&env);
            set_blocked_supply(&env, blocked.checked_sub(value).expect("underflow"));
        }

        set_staking_data(&env, id, &staking_struct);
        env.events().publish_event(&StakingDisabledEvent {
            id: id,
            amount: value,
        });
    }

    fn claim(env: Env, caller: Address, id: u64) -> u128 {
        caller.require_auth();
        let asset: AssetDefinition = Self::fetch_asset_data(&env);

        let yld_token: Address = Self::fetch_yld_token(&env);
        let owner: Address = Self::yld_owner_of(&env, &yld_token, id as u32);

        if caller != owner && caller != asset.issuer {
            panic_with_error!(&env, CustomContractError::UnauthorizedCaller);
        }

        let _metadata: YLDMetadata = Self::fetch_yld_metadata(&env, &yld_token, id as u32);
        let staking_struct: StakingStruct = get_staking_data(&env, id);
        if !staking_struct.is_active {
            panic_with_error!(&env, CustomContractError::StakingBlocked);
        }

        let mut staking_struct: StakingStruct = Self::_update_rewards(&env, staking_struct, id);

        let reward = staking_struct.earned;
        if reward > 0 {
            staking_struct.earned = 0u128;

            let token_client = UsstTokenClient::new(&env, &asset.token);
            let _: () = token_client.transfer(
                &env.current_contract_address(),
                &owner,
                &(DecimalConverter::convert_to_i128(&env, reward)),
            );

            env.events().publish_event(&RewardClaimedEvent {
                token_id: id,
                amount: reward,
            });
        }
        set_staking_data(&env, id, &staking_struct);

        reward
    }

    fn withdraw_excess_rewards(env: Env, caller: Address) {
        caller.require_auth();
        let asset: AssetDefinition = Self::fetch_asset_data(&env);

        let registry: Address = get_registry(&env);
        let stbl_register_client = StblRegisterClient::new(&env, &registry);
        let treasury: Address = stbl_register_client.fetch_treasury();

        if caller != treasury {
            panic_with_error!(&env, CustomContractError::UnauthorizedCaller);
        }

        // Blocked positions still exist (their stake and any non-forfeited
        // earned rewards are held here), so they also prevent a sweep.
        let total_supply: u128 = get_total_supply(&env);
        let blocked_supply: u128 = get_blocked_supply(&env);
        if !asset.is_in_emergency_stop() && (total_supply != 0 || blocked_supply != 0) {
            panic_with_error!(&env, CustomContractError::UnclaimedRewardsExist);
        }

        let token_client = UsstTokenClient::new(&env, &asset.token);
        let excess_rewards: i128 = token_client.balance(&env.current_contract_address());

        if excess_rewards == 0 {
            panic_with_error!(&env, CustomContractError::NoExcessRewards);
        }
        let _: () =
            token_client.transfer(&env.current_contract_address(), &caller, &excess_rewards);

        env.events().publish_event(&ExcessRewardsWithdrawnEvent {
            amount: excess_rewards,
        });
    }

    fn fetch_asset_id(env: Env) -> u64 {
        get_asset_id(&env)
    }

    fn fetch_registry(env: Env) -> Address {
        get_registry(&env)
    }

    fn fetch_previous_distribution(env: Env) -> u64 {
        get_previous_distribution(&env)
    }

    fn fetch_total_supply(env: Env) -> u128 {
        get_total_supply(&env)
    }

    fn fetch_reward_index(env: Env) -> u128 {
        get_reward_index(&env)
    }

    fn fetch_staking_data(env: Env, id: u64) -> StakingStruct {
        get_staking_data(&env, id)
    }

    fn fetch_blocked_supply(env: Env) -> u128 {
        get_blocked_supply(&env)
    }

    fn block_staking(env: Env, caller: Address, id: u64, forfeit: bool) -> u128 {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, DEFAULT_ADMIN_ROLE));

        let staking_struct = get_staking_data(&env, id);
        if !staking_struct.is_active {
            panic_with_error!(&env, CustomContractError::StakingAlreadyBlocked);
        }
        // Settle everything accrued up to this point, then freeze the position.
        let mut staking_struct: StakingStruct = Self::_update_rewards(&env, staking_struct, id);

        // Move the stake out of the distribution base: from now on every
        // distribute_reward() is shared only among active positions.
        let total = get_total_supply(&env);
        set_total_supply(
            &env,
            total
                .checked_sub(staking_struct.balance)
                .expect("underflow"),
        );
        let blocked = get_blocked_supply(&env);
        set_blocked_supply(
            &env,
            blocked
                .checked_add(staking_struct.balance)
                .expect("blocked overflow"),
        );
        staking_struct.is_active = false;

        // Optionally confiscate rewards accrued before the block to treasury.
        let mut forfeited: u128 = 0;
        if forfeit && staking_struct.earned > 0 {
            forfeited = staking_struct.earned;
            staking_struct.earned = 0;

            let registry: Address = get_registry(&env);
            let stbl_register_client = StblRegisterClient::new(&env, &registry);
            let asset: Option<AssetDefinition> =
                stbl_register_client.fetch_asset_data(&get_asset_id(&env));
            if asset.is_none() {
                panic_with_error!(&env, CustomContractError::AssetNotFound);
            }
            let treasury: Address = stbl_register_client.fetch_treasury();
            let token_client = UsstTokenClient::new(&env, &asset.unwrap().token);
            let _: () = token_client.transfer(
                &env.current_contract_address(),
                &treasury,
                &(DecimalConverter::convert_to_i128(&env, forfeited)),
            );
        }

        set_staking_data(&env, id, &staking_struct);
        env.events().publish_event(&StakingBlockedEvent {
            id,
            balance: staking_struct.balance,
            forfeited,
        });
        forfeited
    }

    fn unblock_staking(env: Env, caller: Address, id: u64) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, DEFAULT_ADMIN_ROLE));

        let mut staking_struct = get_staking_data(&env, id);
        if staking_struct.is_active {
            panic_with_error!(&env, CustomContractError::StakingNotBlocked);
        }
        // Start accruing from the current index: nothing distributed while
        // blocked is ever credited back to this position.
        staking_struct.reward_index = get_reward_index(&env);
        staking_struct.is_active = true;

        let blocked = get_blocked_supply(&env);
        set_blocked_supply(
            &env,
            blocked
                .checked_sub(staking_struct.balance)
                .expect("underflow"),
        );
        let total = get_total_supply(&env);
        set_total_supply(
            &env,
            total
                .checked_add(staking_struct.balance)
                .expect("total overflow"),
        );

        set_staking_data(&env, id, &staking_struct);
        env.events().publish_event(&StakingUnblockedEvent {
            id,
            balance: staking_struct.balance,
        });
    }
}

impl_access_control_for!(AssetYieldDistributor);

#[cfg(feature = "test-contract")]
mod test;
