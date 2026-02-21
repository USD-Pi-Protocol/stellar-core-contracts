use soroban_sdk::{contractclient, Address, Env};
use stbl_core_types::asset_definition::{VaultStruct, YLDMetadata};

#[contractclient(name = "VaultClient")]
pub trait YldSplitterTrait {
    fn version(env: Env) -> u64;

    fn deposit_erc20(env: Env, caller: Address, from: Address, yld_metadata: YLDMetadata);

    fn withdraw_erc20(env: Env, caller: Address, to: Address, yld_metadata: YLDMetadata) -> u128;

    fn distribute_yield(env: Env, caller: Address);

    fn calculate_price_differentiation(env: Env) -> u128;

    fn withdraw_fees(env: Env, caller: Address);

    fn emergency_withdraw(env: Env, caller: Address);

    fn fetch_asset_id(env: Env) -> u64;

    fn fetch_registry(env: Env) -> Address;

    fn fetch_vault_data(env: Env) -> VaultStruct;
}
