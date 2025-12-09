use soroban_sdk::{contractevent, Address, Bytes, BytesN};

#[contractevent]
#[derive(Clone)]
pub struct ContractUpgradedEvent {
    pub new_impl: BytesN<32>,
}

#[contractevent]
#[derive(Clone)]
pub struct BridgeMint {
    pub to: Address,
    pub amount: u128,
    pub data: Bytes,
}

#[contractevent]
#[derive(Clone)]
pub struct BridgeBurn {
    pub from: Address,
    pub amount: u128,
    pub data: Bytes,
}

#[contractevent]
#[derive(Clone)]
pub struct Blacklisted {
    pub account: Address,
}

#[contractevent]
#[derive(Clone)]
pub struct Unblacklisted {
    pub account: Address,
}
