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

    /// Sum of the balances of blocked positions (excluded from total supply).
    fn fetch_blocked_supply(env: Env) -> u128;

    /// Admin only. Removes a position from yield distribution: its balance is
    /// taken out of total supply, so later distributions go only to active
    /// positions. Rewards accrued before the block are sent to treasury when
    /// `forfeit` is true, otherwise kept on the position. Returns the amount
    /// forfeited.
    fn block_staking(env: Env, caller: Address, id: u64, forfeit: bool) -> u128;

    /// Admin only. Puts a blocked position back into distribution. Nothing
    /// distributed while it was blocked is credited to it.
    fn unblock_staking(env: Env, caller: Address, id: u64);
}
