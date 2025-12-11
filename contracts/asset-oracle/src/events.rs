use soroban_sdk::{contractevent, Address, BytesN};
use stbl_core_types::asset_definition::YLDMetadata;

#[contractevent]
#[derive(Clone)]
pub struct OracleEnabledEvent {}

#[contractevent]
#[derive(Clone)]
pub struct OracleDisabledEvent {}

#[contractevent]
#[derive(Clone)]
pub struct OracleSetDecimalsEvent {
    pub decimals: u32,
}

#[contractevent]
#[derive(Clone)]
pub struct OracleSetPriceThresholdEvent {
    pub threshold: u64,
}

#[contractevent]
#[derive(Clone)]
pub struct ContractUpgradedEvent {
    pub new_impl: BytesN<32>,
}
