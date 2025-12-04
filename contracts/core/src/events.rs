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
    pub nft_id: u64,
}

#[contractevent]
#[derive(Clone)]
pub struct ExitEvent {
    pub asset_id: u64,
    pub from: Address,
    pub amount: u64,
    pub token_id: u64,
}
