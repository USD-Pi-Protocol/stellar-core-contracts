use soroban_sdk::{contractevent, Address, BytesN};
use stbl_core_types::asset_definition::YLDMetadata;

#[contractevent]
#[derive(Clone)]
pub struct ContractUpgradedEvent {
    pub new_impl: BytesN<32>,
}

#[contractevent]
#[derive(Clone)]
pub struct PutEvent {
    pub asset_id: u64,
    pub to: Address,
    pub meta: YLDMetadata,
    pub token_id: u32,
}

#[contractevent]
#[derive(Clone)]
pub struct ExitEvent {
    pub asset_id: u64,
    pub from: Address,
    pub amount: u128,
    pub token_id: u32,
}
