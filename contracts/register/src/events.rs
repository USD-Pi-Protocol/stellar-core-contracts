use soroban_sdk::{contractevent, Address, Bytes, BytesN};
use stbl_core_types::asset_definition::{AssetDefinition, AssetStatus};

#[contractevent]
#[derive(Clone)]
pub struct CoreUpdateEvent {
    pub core: Address,
}

#[contractevent]
#[derive(Clone)]
pub struct TreasuryUpdateEvent {
    pub treasury: Address,
}

#[contractevent]
#[derive(Clone)]
pub struct AddAssetEvent {
    pub id: u64,
    pub asset: AssetDefinition,
}

#[contractevent]
#[derive(Clone)]
pub struct SetupAssetEvent {
    pub id: u64,
    pub asset: AssetDefinition,
}

#[contractevent]
#[derive(Clone)]
pub struct CutUpdateEvent {
    pub id: u64,
    pub cut: u128,
}

#[contractevent]
#[derive(Clone)]
pub struct LimitUpdateEvent {
    pub id: u64,
    pub limit: u128,
}

#[contractevent]
#[derive(Clone)]
pub struct FeeUpdateEvent {
    pub id: u64,
    pub deposit_fee: u128,
    pub withdraw_fee: u128,
    pub insurance_fee: u128,
    pub yield_fee: u128,
}

#[contractevent]
#[derive(Clone)]
pub struct DurationUpdateEvent {
    pub id: u64,
    pub duration: u64,
    pub yield_duration: u64,
}

#[contractevent]
#[derive(Clone)]
pub struct AdditionalBufferUpdateEvent {
    pub id: u64,
    pub data: Bytes,
}

#[contractevent]
#[derive(Clone)]
pub struct OracleUpdateEvent {
    pub id: u64,
    pub oracle: Address,
}

#[contractevent]
#[derive(Clone)]
pub struct AssetStateUpdateEvent {
    pub id: u64,
    pub state: AssetStatus,
}

#[contractevent]
#[derive(Clone)]
pub struct AssetDepositIncrementEvent {
    pub id: u64,
    pub amount: u128,
}

#[contractevent]
#[derive(Clone)]
pub struct AssetDepositDecrementEvent {
    pub id: u64,
    pub amount: u128,
}

#[contractevent]
#[derive(Clone)]
pub struct ContractUpgradedEvent {
    pub new_impl: BytesN<32>,
}
