use soroban_sdk::{Address, BytesN, contractevent};

#[contractevent]
#[derive(Clone)]
pub struct ContractUpgradedEvent {
    pub new_impl: BytesN<32>,
}

#[contractevent]
#[derive(Clone)]
pub struct OracleInitialized {
    pub caller: Address,
    pub asset_addr: Address,
    pub initial_price: i128,
    pub max_deviation_bps: u32,
    pub max_age_seconds: u64,
    pub decimals: u32,
    pub timestamp: u64,
}

#[contractevent]
#[derive(Clone)]
pub struct PriceUpdated {
    pub caller: Address,
    pub old_price: i128,
    pub new_price: i128,
    pub old_timestamp: u64,
    pub new_timestamp: u64,
}

#[contractevent]
#[derive(Clone)]
pub struct ConfigUpdated {
    pub caller: Address,
    pub old_max_deviation_bps: u32,
    pub new_max_deviation_bps: u32,
    pub old_max_age_seconds: u64,
    pub new_max_age_seconds: u64,
}
