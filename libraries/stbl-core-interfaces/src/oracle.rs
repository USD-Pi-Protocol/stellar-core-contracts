use soroban_sdk::{contractclient, Address, Env, Vec};

#[contractclient(name = "ExternalOracleClient")]
pub trait ExternalRwaOracle {
    fn get_price_data() -> (u128, u64);
    fn set_price_data(env: Env, price: u128);
}

#[contractclient(name = "AssetOracleClient")]
pub trait OracleTrait {
    fn version(env: Env) -> u64;

    fn setup_asset(env: Env, caller: Address, asset_addr: Address);

    fn is_enabled(env: Env) -> bool;

    fn enable_oracle(env: Env, caller: Address);

    fn disable_oracle(env: Env, caller: Address);

    fn set_price_decimals(env: Env, caller: Address, decimals: u32);

    fn set_price_threshold(env: Env, caller: Address, threshold: u64);

    fn get_price_decimals(env: Env) -> u32;

    fn fetch_price_threshold(env: Env) -> u64;

    fn fetch_price(env: Env) -> u128;

    fn fetch_forward_price(env: Env, asset_amount: u128) -> u128;

    fn fetch_forward_prices(env: Env, asset_amounts: Vec<u128>) -> Vec<u128>;

    fn fetch_inverse_price(env: Env, asset_value: u128) -> u128;

    fn fetch_inverse_prices(env: Env, asset_values: Vec<u128>) -> Vec<u128>;

    fn get_rwa_oracle(env: Env) -> Address;

    fn get_cached_price(env: Env) -> u128;
}
