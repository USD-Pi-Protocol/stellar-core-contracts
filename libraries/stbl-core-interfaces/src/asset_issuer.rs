use soroban_sdk::{contractclient, Address, Env, String, Vec};

#[contractclient(name = "AssetIssuerClient")]
pub trait AssetIssuertrait {
    fn grant_role(env: Env, caller: Address, account: Address, role: String) -> bool;

    fn revoke_role(env: Env, caller: Address, account: Address, role: String) -> bool;

    fn renounce_role(env: Env, caller: Address, account: Address, role: String) -> bool;

    fn modify_staking(
        env: Env,
        caller: Address,
        token_ids: Vec<u32>,
        stakes: Vec<u128>,
        flags: Vec<bool>,
    );

    fn has_role(env: Env, account: Address, role: String) -> bool;

    fn get_role_admin(env: Env, role: String) -> String;
}
