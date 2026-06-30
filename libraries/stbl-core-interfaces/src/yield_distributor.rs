use soroban_sdk::{contractclient, Address, Env};
use stbl_core_types::asset_definition::StakingStruct;

#[contractclient(name = "YieldDistributorClient")]
pub trait YieldDistributorTrait {
    fn version(env: Env) -> u64;

    fn distribute_reward(env: Env, caller: Address, reward: u128);

    fn calculate_rewards_earned(env: Env, id: u64) -> u128;

    fn enable_staking(env: Env, caller: Address, asset_id: u64, value: u128);

    fn disable_staking(env: Env, caller: Address, asset_id: u64, value: u128);

    fn claim(env: Env, caller: Address, asset_id: u64) -> u128;

    fn withdraw_excess_rewards(env: Env, caller: Address);

    fn fetch_asset_id(env: Env) -> u64;

    fn fetch_registry(env: Env) -> Address;

    fn fetch_previous_distribution(env: Env) -> u64;

    fn fetch_total_supply(env: Env) -> u128;

    fn fetch_reward_index(env: Env) -> u128;

    fn fetch_staking_data(env: Env, id: u64) -> StakingStruct;
}
