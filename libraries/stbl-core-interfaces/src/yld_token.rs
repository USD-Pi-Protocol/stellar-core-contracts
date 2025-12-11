use soroban_sdk::{contractclient, Address, Env, String};
use stbl_core_types::asset_definition::YLDMetadata;

#[contractclient(name = "YldTokenClient")]
pub trait YldTokenTrait {
    fn version(env: Env) -> u64;

    fn get_token_url(env: Env, token_id: String) -> String;

    fn get_nft_data(env: Env, token_id: u32) -> Option<YLDMetadata>;

    fn set_base_uri(env: Env, caller: Address, base_uri: String);

    fn mint(env: Env, caller: Address, to: Address, yld_metadata: YLDMetadata) -> u32;

    fn burn(env: Env, caller: Address, from: Address, token_id: u32);

    fn disable_nft(env: Env, caller: Address, token_id: u32);

    fn enable_nft(env: Env, caller: Address, token_id: u32);

    // Fungible Token Function
    fn transfer(env: &Env, from: Address, to: Address, token_id: u32);

    fn transfer_from(env: &Env, spender: Address, from: Address, to: Address, token_id: u32);

    fn balance(e: &Env, account: Address) -> u32;

    fn owner_of(e: &Env, token_id: u32) -> Address;

    fn approve(
        e: &Env,
        approver: Address,
        approved: Address,
        token_id: u32,
        live_until_ledger: u32,
    );

    fn approve_for_all(e: &Env, owner: Address, operator: Address, live_until_ledger: u32);

    fn get_approved(e: &Env, token_id: u32) -> Option<Address>;

    fn is_approved_for_all(e: &Env, owner: Address, operator: Address) -> bool;

    fn name(e: &Env) -> String;

    fn symbol(env: &Env) -> String;

    fn token_uri(e: &Env, token_id: u32) -> String;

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
