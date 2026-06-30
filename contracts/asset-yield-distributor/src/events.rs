use soroban_sdk::{contractevent, BytesN};

//
// -------------------------- EVENTS --------------------------
// In Soroban, events must be defined as structs.
//

#[derive(Clone)]
#[contractevent]
pub struct RewardDistributedEvent {
    pub amount: u128,
}

#[derive(Clone)]
#[contractevent]
pub struct StakingEnabledEvent {
    pub id: u64,
    pub amount: u128,
}

#[derive(Clone)]
#[contractevent]
pub struct StakingDisabledEvent {
    pub id: u64,
    pub amount: u128,
}

#[derive(Clone)]
#[contractevent]
pub struct RewardClaimedEvent {
    pub token_id: u64,
    pub amount: u128,
}

#[derive(Clone)]
#[contractevent]
pub struct ExcessRewardsWithdrawnEvent {
    pub amount: i128,
}

#[derive(Clone)]
#[contractevent]
pub struct ContractUpgradedEvent {
    pub new_impl: BytesN<32>,
}
