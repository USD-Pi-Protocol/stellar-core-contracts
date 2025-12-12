#![no_std]
use pauser::Pauser;
use soroban_sdk::{contract, contractimpl, contracttype, Address, BytesN, Env, String};

use crate::events::{
    ContractUpgradedEvent, RewardClaimedEvent, RewardDistributedEvent, StakingDisabledEvent,
    StakingEnabledEvent,
};
use access_control::AccessControl;
use stbl_core_interfaces::{
    register::StblRegisterClient, usst_token::UsstTokenClient,
    yield_distributor::YieldDistributorTrait,
};
use stbl_core_types::asset_definition::{AssetDefinition, StakingStruct};

pub mod errors;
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
}

pub const DEFAULT_ADMIN_ROLE: &str = "DEFAULT_ADMIN_ROLE";
pub const UPGRADER_ROLE: &str = "UPGRADER_ROLE";
const MULTIPLIER: u128 = 1_000_000_000_000_000_000u128; // 1e18

// ---------- small helpers for storage ----------

fn get_version(env: &Env) -> u64 {
    let key = DataKey::Version;
    env.storage().instance().get(&key).unwrap_or(0)
}

fn set_version(env: &Env, version: u64) {
    let key = DataKey::Version;
    env.storage().instance().set(&key, &version);
}

fn get_registry(env: &Env) -> Address {
    let key = DataKey::Registry;
    env.storage().instance().get(&key).unwrap()
}

fn set_registry(env: &Env, address: &Address) {
    let key = DataKey::Registry;
    env.storage().instance().set(&key, address);
}

fn get_asset_id(env: &Env) -> u64 {
    let key = DataKey::AssetId;
    env.storage().instance().get(&key).unwrap()
}

fn set_asset_id(env: &Env, asset_id: u64) {
    let key = DataKey::AssetId;
    env.storage().instance().set(&key, &asset_id);
}

fn get_previous_distribution(env: &Env) -> u64 {
    let key = DataKey::PreviousDistribution;
    env.storage().instance().get(&key).unwrap_or(0)
}

fn set_previous_distribution(env: &Env, new_timestamp: u64) {
    let key = DataKey::PreviousDistribution;
    env.storage().instance().set(&key, &new_timestamp);
}

fn get_total_supply(env: &Env) -> u128 {
    let key = DataKey::TotalSupply;
    env.storage().instance().get(&key).unwrap()
}

fn set_total_supply(env: &Env, new_total_supply: u128) {
    let key = DataKey::TotalSupply;
    env.storage().instance().set(&key, &new_total_supply);
}

fn get_reward_index(env: &Env) -> u128 {
    let key = DataKey::RewardIndex;
    env.storage().instance().get(&key).unwrap()
}

fn set_reward_index(env: &Env, reward_index: u128) {
    let key = DataKey::RewardIndex;
    env.storage().instance().set(&key, &reward_index);
}

fn get_staking_data(env: &Env, token_id: u64) -> StakingStruct {
    let key = DataKey::StakingData(token_id);
    env.storage().instance().get(&key).unwrap_or(StakingStruct {
        balance: 0u128,
        reward_index: 0u128,
        earned: 0u128,
        is_active: true,
    })
}

fn set_staking_data(env: &Env, token_id: u64, data: &StakingStruct) {
    let key = DataKey::StakingData(token_id);
    env.storage().instance().set(&key, data);
}

// ----------------- main contract -----------------

#[contract]
pub struct AssetYieldDistributor;

#[contractimpl]
impl AssetYieldDistributor {
    pub fn __constructor(env: Env, caller: Address, registry: Address, asset_id: u64) {
        caller.require_auth();
        AccessControl::init_access_control(&env, &caller);
        AccessControl::grant_role(
            &env,
            &caller,
            &caller,
            &String::from_str(&env, UPGRADER_ROLE),
        );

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
        let reg = StblRegisterClient::new(&env, &registry);

        let role = String::from_str(&env, UPGRADER_ROLE);
        if !reg.has_role(&caller, &role) {
            panic!("STBL_UnauthorizedCaller");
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
    fn assert_issuer(env: &Env, caller: &Address) -> AssetDefinition {
        let asset_id: u64 = get_asset_id(env);
        let registry: Address = get_registry(env);
        let stbl_register_client = StblRegisterClient::new(&env, &registry);
        let asset_data_raw: Option<AssetDefinition> =
            stbl_register_client.fetch_asset_data(&asset_id);

        if asset_data_raw.is_none() {
            panic!("STBL_AssetNotFound");
        }
        let asset_data: AssetDefinition = asset_data_raw.unwrap();
        if !asset_data.is_active() {
            panic!("STBL_Asset_NotInitialized");
        }
        if !asset_data.is_issuer(caller) {
            panic!("STBL_Asset_InvalidIssuer");
        }
        asset_data
    }

    fn _calculate_pending(env: &Env, id: u64) -> u128 {
        let st = get_staking_data(&env, id);
        let rindex = get_reward_index(&env);
        if st.balance == 0 {
            return 0u128;
        }
        // (balance * (rewardIndex - st.reward_index)) / MULTIPLIER
        let diff = rindex.checked_sub(st.reward_index).unwrap_or(0u128);
        let pending = st
            .balance
            .checked_mul(diff)
            .and_then(|v| v.checked_div(MULTIPLIER))
            .unwrap_or(0u128);
        pending
    }
}

#[contractimpl]
impl YieldDistributorTrait for AssetYieldDistributor {
    fn version(_env: Env) -> u64 {
        1
    }

    fn distribute_reward(env: Env, caller: Address, reward: u128) {
        caller.require_auth();
        let asset: AssetDefinition = Self::assert_issuer(&env, &caller);

        let previous_distribution_timestamp = get_previous_distribution(&env);
        let now = env.ledger().timestamp();
        // revert if not enough time
        if previous_distribution_timestamp + asset.yield_duration >= now {
            panic!("STBL_Asset_YieldDurationNotReached");
        }

        let token_client = UsstTokenClient::new(&env, &asset.token.clone().unwrap());
        let _: () = token_client.transfer_from(
            &env.current_contract_address(),
            &caller,
            &env.current_contract_address(),
            &(reward as i128),
        );
        // rewardIndex update:
        let current_total_supply = get_total_supply(&env);
        if current_total_supply == 0 {
            set_previous_distribution(&env, now);
            env.events()
                .publish_event(&RewardDistributedEvent { amount: reward });
            return;
        }

        // new rewardIndex = rewardIndex + (reward * MULTIPLIER) / total_supply
        let mut reward_index = get_reward_index(&env);
        let reward_index_delta = (reward
            .checked_mul(MULTIPLIER)
            .expect("mul overflow")
            .checked_div(current_total_supply)
            .expect("div by zero"))
        .into();
        reward_index = reward_index
            .checked_add(reward_index_delta)
            .expect("reward index add overflow");
        set_reward_index(&env, reward_index);
        set_previous_distribution(&env, now);

        env.events()
            .publish_event(&RewardDistributedEvent { amount: reward });
    }

    fn calculate_rewards_earned(env: Env, id: u64) -> u128 {
        let st = get_staking_data(&env, id);
        let pending = Self::_calculate_pending(&env, id);
        st.earned.checked_add(pending).unwrap_or(st.earned)
    }

    fn enable_staking(env: Env, caller: Address, asset_id: u64, value: u128) {
        // check issuer: registry.fetch_asset_data(asset_id).issuer == caller
        caller.require_auth();
        let _asset: AssetDefinition = Self::assert_issuer(&env, &caller);

        // update pending earned and reward index
        let mut st = get_staking_data(&env, asset_id);
        // update earned
        let pending = Self::_calculate_pending(&env, asset_id);
        st.earned = st.earned.checked_add(pending).expect("earned overflow");
        // update reward_index to current
        let rindex = get_reward_index(&env);
        st.reward_index = rindex;
        // update balance and total supply
        st.balance = st.balance.checked_add(value).expect("balance overflow");
        let total = get_total_supply(&env);
        set_total_supply(&env, total.checked_add(value).expect("total overflow"));
        set_staking_data(&env, asset_id, &st);

        env.events().publish_event(&StakingEnabledEvent {
            id: asset_id,
            amount: value,
        });
    }

    fn disable_staking(env: Env, caller: Address, asset_id: u64, value: u128) {
        // check issuer: registry.fetch_asset_data(asset_id).issuer == caller
        caller.require_auth();
        let _asset: AssetDefinition = Self::assert_issuer(&env, &caller);

        let mut st = get_staking_data(&env, asset_id);
        // update pending earned
        let pending = Self::_calculate_pending(&env, asset_id);
        st.earned = st.earned.checked_add(pending).expect("earned overflow");

        // decrement balance & total supply
        if value > st.balance {
            panic!("balance underflow");
        }
        st.balance = st.balance.checked_sub(value).expect("underflow");
        let total = get_total_supply(&env);
        set_total_supply(&env, total.checked_sub(value).expect("underflow"));

        // update reward index snapshot for this staker
        let rindex = get_reward_index(&env);
        st.reward_index = rindex;

        set_staking_data(&env, asset_id, &st);
        env.events().publish_event(&StakingDisabledEvent {
            id: asset_id,
            amount: value,
        });
    }

    fn claim(env: Env, caller: Address, asset_id: u64) -> u128 {
        // check issuer: registry.fetch_asset_data(asset_id).issuer == caller
        caller.require_auth();
        let _asset: AssetDefinition = Self::assert_issuer(&env, &caller);

        let mut st = get_staking_data(&env, asset_id);
        // if NFT disabled and caller != issuer, revert -> we can't fetch NFT metadata here without YLD client
        // Update pending:
        let pending = Self::_calculate_pending(&env, asset_id);
        st.earned = st.earned.checked_add(pending).expect("earned overflow");
        st.reward_index = get_reward_index(&env);

        let reward = st.earned;
        if reward > 0 {
            st.earned = 0u128;
            set_staking_data(&env, asset_id, &st);

            // ** NOTE **
            // Transfer reward tokens to NFT owner:
            // You should use your project's token client to transfer token to NFT owner:
            // let token_addr = asset.token.expect("token missing");
            // let yld_addr = reg_client.fetch_yld_token();
            // let yld_client = YldClient::new(&env, &yld_addr);
            // let owner = yld_client.owner_of(&id);
            // let ft = MyFungibleClient::new(&env, &token_addr);
            // ft.transfer(&env.current_contract_address(), &owner, reward);

            env.events().publish_event(&RewardClaimedEvent {
                token_id: asset_id,
                amount: reward,
            });
        } else {
            // still update stored struct
            set_staking_data(&env, asset_id, &st);
        }

        reward
    }

    fn fetch_asset_id(env: Env) -> u64 {
        get_asset_id(&env)
    }

    fn fetch_registry(env: Env) -> Address {
        get_registry(&env)
    }

    // ---------- Access Control ----------
    fn grant_role(env: Env, caller: Address, account: Address, role: String) -> bool {
        AccessControl::grant_role(&env, &caller, &account, &role);
        true
    }

    fn revoke_role(env: Env, caller: Address, account: Address, role: String) -> bool {
        AccessControl::revoke_role(&env, &caller, &account, &role);
        true
    }

    fn renounce_role(env: Env, caller: Address, account: Address, role: String) -> bool {
        AccessControl::renounce_role(&env, &caller, &account, &role);
        true
    }

    fn update_role_admin(env: Env, caller: Address, role: String, new_admin_role: String) -> bool {
        AccessControl::update_role_admin(&env, &caller, &role, &new_admin_role);
        true
    }

    fn has_role(env: Env, account: Address, role: String) -> bool {
        AccessControl::has_role(&env, &account, &role)
    }

    fn get_role_admin(env: Env, role: String) -> String {
        AccessControl::get_role_admin(&env, &role)
    }

    // ---------- Pauser ----------
    fn pause(env: Env, caller: Address) -> bool {
        Pauser::pause(&env, &caller);
        true
    }

    fn unpause(env: Env, caller: Address) -> bool {
        Pauser::unpause(&env, &caller);
        true
    }

    fn is_paused(env: Env) -> bool {
        Pauser::is_paused(&env)
    }
}
#[cfg(feature = "test-contract")]
mod test;
