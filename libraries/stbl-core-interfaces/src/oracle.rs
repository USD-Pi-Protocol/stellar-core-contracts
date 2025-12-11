use soroban_sdk::{contractclient, Address, Env, String};

#[contractclient(name = "ExternalOracleClient")]
pub trait ExternalRwaOracle {
    fn get_price_data() -> (u128, u64);
}

#[contractclient(name = "AssetOracleClient")]
pub trait OracleTrait {
    fn version(env: Env) -> u64;

    fn enable_oracle(env: Env, caller: Address);

    fn disable_oracle(env: Env, caller: Address);

    fn set_price_decimals(env: Env, caller: Address, decimals: u32);

    fn set_price_threshold(env: Env, caller: Address, threshold: u64);

    fn get_price_decimals(env: Env) -> u32;

    fn fetch_price_threshold(env: Env) -> u64;

    fn fetch_price(env: Env) -> u128;

    fn fetch_forward_price(env: Env, asset_amount: u128) -> u128;

    fn fetch_inverse_price(env: Env, asset_value: u128) -> u128;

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
