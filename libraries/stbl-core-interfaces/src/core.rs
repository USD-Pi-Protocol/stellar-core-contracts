use soroban_sdk::{contractclient, Address, BytesN, Env};

use stbl_core_types::asset_definition::YLDMetadata;

#[contractclient(name = "StblCoreClient")]
pub trait StblCoreTrait {
    fn __constructor(env: Env, caller: Address, registry: Address);

    fn upgrade(env: Env, caller: Address, new_wasm_hash: BytesN<32>);

    fn version(env: Env) -> u64;

    fn put(env: Env, caller: Address, to: Address, meta: YLDMetadata) -> u32;

    fn exit(env: Env, caller: Address, asset_id: u64, from: Address, token_id: u32, value: u128);

    fn fetch_usst_token(env: Env) -> Address;

    fn fetch_yld_token(env: Env) -> Address;

    fn fetch_registry(env: Env) -> Address;
}
