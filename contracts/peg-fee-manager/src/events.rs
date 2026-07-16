use soroban_sdk::{contractevent, Vec};

#[contractevent]
#[derive(Clone)]
pub struct FeesUpdateEvent {
    pub deposit_fee: u128,
    pub withdraw_fee: u128,
    /// ids of assets that were actually updated
    pub updated_ids: Vec<u64>,
    /// ids of assets skipped (not found, not Enabled, or would exceed FEES_CONSTANT)
    pub skipped_ids: Vec<u64>,
}
