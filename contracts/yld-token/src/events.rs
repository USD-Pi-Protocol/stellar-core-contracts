use soroban_sdk::{contractevent, Address, BytesN};

#[contractevent]
#[derive(Clone)]
pub struct ContractUpgradedEvent {
    pub new_impl: BytesN<32>,
}

#[contractevent]
#[derive(Clone)]
pub struct MintEvent {
    pub to: Address,
    pub token_id: u32,
    pub asset_id: u64,
}

#[contractevent]
#[derive(Clone)]
pub struct BurnEvent {
    pub from: Address,
    pub token_id: u32,
    pub asset_id: u64,
}

#[contractevent]
#[derive(Clone)]
pub struct Blacklisted {
    pub account: Address,
}

#[contractevent]
#[derive(Clone)]
pub struct NFTEnabled {
    pub token_id: u32,
}

#[contractevent]
#[derive(Clone)]
pub struct NFTDisabled {
    pub token_id: u32,
}
