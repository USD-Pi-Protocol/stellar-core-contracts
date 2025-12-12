use soroban_sdk::{contractclient, Address, Env, String};

#[contractclient(name = "YieldDistributorClient")]
pub trait YieldDistributorTrait {
    fn version(env: Env) -> u64;

    fn distribute_reward(env: Env, caller: Address, reward: u128);

    fn calculate_rewards_earned(env: Env, id: u64) -> u128;

    fn enable_staking(env: Env, caller: Address, asset_id: u64, value: u128);

    fn disable_staking(env: Env, caller: Address, asset_id: u64, value: u128);

    fn claim(env: Env, caller: Address, asset_id: u64) -> u128;

    fn fetch_asset_id(env: Env) -> u64;

    fn fetch_registry(env: Env) -> Address;

    // ---------- Access Control ----------
    fn grant_role(env: Env, caller: Address, account: Address, role: String) -> bool;

    fn revoke_role(env: Env, caller: Address, account: Address, role: String) -> bool;

    fn renounce_role(env: Env, caller: Address, account: Address, role: String) -> bool;

    fn update_role_admin(env: Env, caller: Address, role: String, new_admin_role: String) -> bool;

    fn has_role(env: Env, account: Address, role: String) -> bool;

    fn get_role_admin(env: Env, role: String) -> String;

    // ---------- Pauser ----------
    fn pause(env: Env, caller: Address) -> bool;

    fn unpause(env: Env, caller: Address) -> bool;

    fn is_paused(env: Env) -> bool;
}
