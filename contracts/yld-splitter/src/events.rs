use soroban_sdk::{contractevent, BytesN};

#[contractevent]
#[derive(Clone)]
pub struct ContractUpgradedEvent {
    pub new_impl: BytesN<32>,
}
