use soroban_sdk::{contractclient, Address, Env, Vec};
use stbl_core_types::asset_definition::VaultStruct;

#[contractclient(name = "AssetIssuerClient")]
pub trait AssetIssuerTrait {
    fn deposit(env: Env, caller: Address, asset_value: u128, min_usst_receive: Option<u128>)
        -> u32;

    fn deposit_for(
        env: Env,
        caller: Address,
        asset_value: u128,
        yld_receiver: Address,
        min_usst_receive: Option<u128>,
    ) -> u32;

    fn withdraw(env: Env, caller: Address, token_id: u32, min_asset_receive: Option<u128>);

    // fn withdraw_for(env: Env, caller: Address, token_id: u32, owner: Address);

    fn withdraw_expired(env: Env, caller: Address, token_id: u32);

    fn modify_staking(
        env: Env,
        caller: Address,
        token_ids: Vec<u32>,
        stakes: Vec<u128>,
        flags: Vec<bool>,
    );

    fn distribute_yield(env: Env, caller: Address);

    fn withdraw_fees(env: Env, caller: Address);

    fn emergency_withdraw(env: Env, caller: Address);

    // ---------- views ----------
    fn fetch_vault_data(env: Env) -> VaultStruct;

    fn calculate_price_differentiation(env: Env) -> u128;

    fn version(env: Env) -> u64;

    fn fetch_asset_id(env: Env) -> u64;

    fn fetch_registry(env: Env) -> Address;
}
