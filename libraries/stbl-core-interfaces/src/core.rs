use soroban_sdk::{contractclient, Address, Env, String};

use stbl_core_types::asset_definition::YLDMetadata;

#[contractclient(name = "StblCoreClient")]
pub trait StblCore {
    fn version(env: Env) -> u64;

    fn put(env: Env, caller: Address, to: Address, meta: YLDMetadata) -> u32;

    fn exit(env: Env, caller: Address, asset_id: u64, from: Address, token_id: u32, value: u128);

    fn fetch_usst_token(env: Env) -> Address;

    fn fetch_yld_token(env: Env) -> Address;

    fn fetch_registry(env: Env) -> Address;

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
