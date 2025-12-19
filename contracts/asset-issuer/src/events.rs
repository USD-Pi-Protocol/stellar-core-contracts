use soroban_sdk::{contractevent, Address, BytesN};
use stbl_core_types::asset_definition::YLDMetadata;

#[contractevent]
#[derive(Clone)]
pub struct WithdrawAssetTreasuryEvent {
    pub treasury: Address,
    pub token_id: u32,
    pub yld_metadata: YLDMetadata,
}

#[contractevent( topics = ["DepositAsset"])]
#[derive(Clone)]
pub struct DepositAssetEvent {
    pub yld_receiver: Address,
    pub token_id: u32,
    pub yld_metadata: YLDMetadata,
}

#[contractevent]
#[derive(Clone)]
pub struct WithdrawAssetEvent {
    pub owner: Address,
    pub token_id: u32,
    pub yld_metadata: YLDMetadata,
}

#[contractevent]
#[derive(Clone)]
pub struct ContractUpgradedEvent {
    pub new_impl: BytesN<32>,
}
