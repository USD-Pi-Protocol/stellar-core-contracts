use soroban_sdk::{contractevent, String};

#[contractevent]
#[derive(Clone)]
pub struct ContractVersionUpdateEvent {
    pub old_name: String,
    pub old_version: u32,
    pub new_name: String,
    pub new_version: u32,
}
