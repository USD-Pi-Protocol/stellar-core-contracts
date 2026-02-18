use soroban_sdk::{contractclient, Address, Env, Vec};

use stbl_core_types::asset_definition::YLDMetadata;

#[contractclient(name = "StblCoreClient")]
pub trait StblCore {
    fn version(env: Env) -> u64;

    fn put(env: Env, caller: Address, to: Address, meta: YLDMetadata) -> u32;

    fn exit(env: Env, caller: Address, asset_id: u64, from: Address, token_id: u32, value: u128);

    fn yld_split(
        env: Env,
        caller: Address,
        yld_owner: Address,
        old_token_id: u32,
        old_metadata: YLDMetadata,
        new_metadatas: Vec<YLDMetadata>,
    ) -> Vec<u32>;

    fn fetch_usst_token(env: Env) -> Address;

    fn fetch_yld_token(env: Env) -> Address;

    fn fetch_registry(env: Env) -> Address;
}
