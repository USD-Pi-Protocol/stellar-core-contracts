use soroban_sdk::{contractclient, Bytes, BytesN, Env, String};

use stbl_core_types::asset_definition::AssetDefinition;

use soroban_sdk::{Address, Vec};

#[contractclient(name = "StblRegisterClient")]
pub trait StblRegisterTrait {
    fn __constructor(env: Env, caller: Address, yld: Address, usst: Address);

    fn upgrade(env: Env, caller: Address, new_wasm_hash: BytesN<32>);

    fn set_core(env: Env, caller: Address, core: Address);

    fn set_treasury(env: Env, caller: Address, treasury: Address);

    fn add_asset(
        env: Env,
        caller: Address,
        name: String,
        desc: String,
        asset_type: u32,
        contract_type: u32,
        agg_type: bool,
    ) -> u64;

    fn setup_asset(
        env: Env,
        caller: Address,
        id: u64,
        // contract_addr, issuance_addr, dist_addr, oracle,
        addresses: Vec<Address>,
        cut: u128,
        limit: u128,
        // deposit_fee, withdraw_fee, yield_fee, insurance_fee
        fees: Vec<u128>,
        duration: u64,
        yield_duration: u64,
        additional_bytes: Bytes,
    );

    fn set_cut(env: Env, caller: Address, id: u64, cut: u128);

    fn set_limits(env: Env, caller: Address, id: u64, limit: u128, min_deposit_amount: u128);

    fn set_fees(
        env: Env,
        caller: Address,
        id: u64,
        deposit_fee: u128,
        withdraw_fee: u128,
        yield_fee: u128,
        insurance_fee: u128,
    );

    fn set_durations(env: Env, caller: Address, id: u64, duration: u64, yield_duration: u64);

    fn set_additional_buffer(env: Env, caller: Address, id: u64, data: Bytes);

    fn set_oracle(env: Env, caller: Address, id: u64, oracle: Address);

    fn disable_asset(env: Env, caller: Address, id: u64);

    fn enable_asset(env: Env, caller: Address, id: u64);

    fn emergency_stop_asset(env: Env, caller: Address, id: u64);

    fn increment_asset_deposits(env: Env, caller: Address, id: u64, amount: u128);

    fn decrement_asset_deposits(env: Env, caller: Address, id: u64, amount: u128);

    // ---------- views ----------
    fn get_contract_version(env: Env) -> (String, u32);

    fn fetch_asset_data(env: Env, id: u64) -> Option<AssetDefinition>;

    fn fetch_usst_token(env: Env) -> Address;

    fn fetch_yld_token(env: Env) -> Address;

    fn fetch_core(env: Env) -> Address;

    fn fetch_treasury(env: Env) -> Address;

    fn fetch_counter(env: Env) -> u64;

    fn fetch_deposits(env: Env, asset_id: u64) -> u128;

    fn is_deposit_limit_reached(env: Env, asset_id: u64, amount: u128) -> bool;
}
