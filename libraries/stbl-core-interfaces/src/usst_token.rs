use soroban_sdk::{contractclient, Address, Bytes, Env, String};

#[contractclient(name = "UsstTokenClient")]
pub trait UsstTokenTrait {
    fn version(env: Env) -> u64;

    fn is_blacklisted(env: Env, account: Address) -> bool;

    fn enable_blacklist(env: Env, caller: Address, account: Address);

    fn disable_blacklist(env: Env, caller: Address, account: Address);

    fn mint(env: Env, caller: Address, to: Address, amount: u128);

    fn burn(env: Env, from: Address, amount: i128);

    fn burn_from(env: &Env, spender: Address, from: Address, amount: i128);

    fn bridge_mint(env: Env, caller: Address, to: Address, amount: u128, data: Bytes);

    fn bridge_burn(env: Env, caller: Address, from: Address, amount: u128, data: Bytes);

    // Fungible Token Function
    fn transfer(env: &Env, from: Address, to: Address, amount: i128);

    fn transfer_from(env: &Env, spender: Address, from: Address, to: Address, amount: i128);

    fn total_supply(env: &Env) -> i128;

    fn balance(env: &Env, account: Address) -> i128;

    fn allowance(env: &Env, owner: Address, spender: Address) -> i128;

    fn approve(env: &Env, owner: Address, spender: Address, amount: i128, live_until_ledger: u32);

    fn decimals(env: &Env) -> u32;

    fn name(env: &Env) -> String;

    fn symbol(env: &Env) -> String;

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
