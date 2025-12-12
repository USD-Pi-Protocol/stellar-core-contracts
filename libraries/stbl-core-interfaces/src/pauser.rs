use soroban_sdk::{contractclient, Address, Env};

#[contractclient(name = "PauserClient")]
pub trait PauserTrait {
    fn pause(env: Env, caller: Address) -> bool;

    fn unpause(env: Env, caller: Address) -> bool;

    fn is_paused(env: Env) -> bool;
}
