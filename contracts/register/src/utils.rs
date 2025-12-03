use soroban_sdk::{contracttype, Address};

#[contracttype]
#[derive(Clone)]
pub struct AssetAddresses {
    pub contract_addr: Address,
    pub issuance_addr: Address,
    pub dist_addr: Address,
    pub vault_addr: Address,
    pub oracle: Address,
}

#[contracttype]
#[derive(Clone)]
pub struct FeeStruct {
    pub deposit_fee: u64,
    pub withdraw_fee: u64,
    pub yield_fee: u64,
    pub insurance_fee: u64,
}
