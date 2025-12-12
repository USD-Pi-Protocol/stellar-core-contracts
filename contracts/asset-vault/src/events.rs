use soroban_sdk::{contractevent, Address, BytesN};

/// ------------------------------------------------------------
/// Event: depositEvent
/// ------------------------------------------------------------
#[derive(Clone)]
#[contractevent]
pub struct DepositEvent {
    pub token: Address,
    pub from: Address,
    pub deposit_value: u128,
    pub deposit_fee: u128,
    pub insurance_fee: u128,
    pub haircut: u128,
    pub deposit_fees_asset_value: u128,
    pub insurance_fee_asset_value: u128,
}

/// ------------------------------------------------------------
/// Event: withdrawEvent
/// ------------------------------------------------------------
#[derive(Clone)]
#[contractevent]
pub struct WithdrawEvent {
    pub token: Address,
    pub to: Address,
    pub net_value: u128,
    pub withdraw_fee: u128,
    pub withdraw_fee_asset_value: u128,
    pub haircut: u128,
}

/// ------------------------------------------------------------
/// Event: YieldDistributed
/// ------------------------------------------------------------
#[derive(Clone)]
#[contractevent]
pub struct YieldDistributedEvent {
    pub token: Address,
    pub distributor: Address,
    pub net_yield: u128,
    pub yield_fee: u128,
    pub yield_value: u128,
}

/// ------------------------------------------------------------
/// Event: FeesWithdrawn
/// ------------------------------------------------------------
#[derive(Clone)]
#[contractevent]
pub struct FeesWithdrawnEvent {
    pub treasury: Address,
    pub deposit_fees: u128,
    pub withdraw_fees: u128,
    pub yield_fees: u128,
    pub insurance_fees: u128,
    pub total_fees_asset_value: u128,
}

/// ------------------------------------------------------------
/// Event: EmergencyFundsWithdraw
/// ------------------------------------------------------------
#[derive(Clone)]
#[contractevent]
pub struct EmergencyFundsWithdrawEvent {
    pub amount: u128,
}

/// ------------------------------------------------------------
/// Event: ContractUpgraded
/// ------------------------------------------------------------
#[derive(Clone)]
#[contractevent]
pub struct ContractUpgradedEvent {
    pub new_impl: BytesN<32>,
}
