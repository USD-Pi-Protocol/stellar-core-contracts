use soroban_sdk::{contractclient, Address, BytesN, Env, String};

#[contractclient(name = "VaultClient")]
pub trait YldSplitterTrait {
    fn __constructor(env: Env, caller: Address, registry: Address);

    fn upgrade(env: Env, caller: Address, new_wasm_hash: BytesN<32>);

    fn split_yld(
        env: Env,
        caller: Address,
        asset_id: u64,
        id: u32,
        split_count: u32,
        split_ratio: u32,
        split_by_count: bool,
    );

    fn get_contract_version(env: Env) -> (String, u32);

    fn fetch_registry(env: Env) -> Address;
}
