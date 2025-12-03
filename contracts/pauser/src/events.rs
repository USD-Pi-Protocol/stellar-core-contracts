use soroban_sdk::{contractevent, Address};

#[contractevent]
#[derive(Clone)]
pub struct Paused {
    pub caller: Address,
}

#[contractevent]
#[derive(Clone)]
pub struct Unpaused {
    pub caller: Address,
}
