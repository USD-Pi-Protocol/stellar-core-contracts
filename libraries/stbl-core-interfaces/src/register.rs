use soroban_sdk::{contractclient, Bytes, Env, String};

use stbl_core_types::asset_definition::AssetDefinition;

use soroban_sdk::{contracttype, Address};

#[contracttype]
#[derive(Clone)]
pub struct AssetAddresses {
    pub contract_addr: Address,
    pub issuance_addr: Address,
    pub dist_addr: Address,
    pub vault_addr: Address,
    pub oracle: Address,
}

#[contracttype]
#[derive(Clone)]
pub struct FeeStruct {
    pub deposit_fee: u128,
    pub withdraw_fee: u128,
    pub yield_fee: u128,
    pub insurance_fee: u128,
}

#[contractclient(name = "StblRegisterClient")]
pub trait StblRegisterTrait {
    fn version(env: Env) -> u64;

    fn set_core(env: Env, caller: Address, core: Address);

    fn set_treasury(env: Env, caller: Address, treasury: Address);

    fn add_asset(
        env: Env,
        caller: Address,
        name: String,
        desc: String,
        contract_type: u32,
        agg_type: bool,
    ) -> u64;

    fn setup_asset(
        env: Env,
        caller: Address,
        id: u64,
        // contract_addr, issuance_addr, dist_addr, vault_addr, oracle,
        addresses: AssetAddresses,
        cut: u128,
        limit: u128,
        fees: FeeStruct,
        duration: u64,
        yield_duration: u64,
        additional_bytes: Bytes,
    );

    fn set_cut(env: Env, caller: Address, id: u64, cut: u128);

    fn set_limit(env: Env, caller: Address, id: u64, limit: u128);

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

    fn fetch_asset_data(env: Env, id: u64) -> Option<AssetDefinition>;

    fn fetch_usst_token(env: Env) -> Address;

    fn fetch_yld_token(env: Env) -> Address;

    fn fetch_core(env: Env) -> Address;

    fn fetch_treasury(env: Env) -> Address;

    fn fetch_counter(env: Env) -> u64;

    fn fetch_deposits(env: Env, asset_id: u64) -> u128;

    fn is_deposit_limit_reached(env: Env, asset_id: u64, amount: u128) -> bool;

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
