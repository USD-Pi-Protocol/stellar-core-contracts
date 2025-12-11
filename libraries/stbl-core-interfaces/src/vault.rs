use soroban_sdk::{contractclient, Address, Env, String};
use stbl_core_types::asset_definition::YLDMetadata;

#[contractclient(name = "VaultClient")]
pub trait VaultTrait {
    fn version(env: Env) -> u64;

    fn deposit_erc20(env: Env, caller: Address, from: Address, yld_metadata: YLDMetadata);

    fn withdraw_erc20(env: Env, caller: Address, to: Address, yld_metadata: YLDMetadata);

    fn distribute_yield(env: Env, caller: Address);

    fn calculate_price_differentiation(env: Env) -> u128;

    fn withdraw_fees(env: Env, caller: Address);

    fn emergency_withdraw(env: &Env, caller: Address);

    fn fetch_asset_id(env: Env) -> u64;

    fn fetch_registry(env: Env) -> Address;

    fn fetch_vault_data(env: &Env);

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
