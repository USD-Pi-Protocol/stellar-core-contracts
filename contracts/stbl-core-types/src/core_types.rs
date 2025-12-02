#![no_std]

use soroban_sdk::{contracttype, Address, Bytes, Env, String};

// Equivalent to `uint256 constant FEES_CONSTANT = 10 ** 9;`
pub const FEES_CONSTANT: u64 = 1_000_000_000;

// ========================================
//  AssetStatus Enum
// ========================================
#[contracttype]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AssetStatus {
    Inactive,
    Initialized,
    Enabled,
    Disabled,
    EmergencyStop,
}

// ========================================
//  FeeStruct
// ========================================

#[contracttype]
#[derive(Clone)]
pub struct FeeStruct {
    pub deposit_fee: u64,        // uint256
    pub hair_cut: u64,           // uint256
    pub withdraw_fee: u64,       // uint256
    pub insurance_fee: u64,      // uint256
    pub duration: u64,           // uint256 (seconds)
    pub yield_duration: u64,     // uint256 (seconds)
}

// ========================================
//  YLD_Metadata
// ========================================

#[contracttype]
#[derive(Clone)]
pub struct YLDMetadata {
    pub asset_id: u64,                     // uint256
    pub uri: String,                       // string
    pub asset_value: u64,                  // uint256
    pub stable_value_gross: u64,           // uint256
    pub stable_value_net: u64,             // uint256
    pub deposit_timestamp: u64,            // uint256
    pub deposit_fee_amount: u64,           // uint256
    pub haircut_amount: u64,               // uint256
    pub haircut_amount_asset_value: u64,   // uint256
    pub withdraw_fee_amount: u64,          // uint256
    pub insurance_fee_amount: u64,         // uint256
    pub fees: FeeStruct,                   // FeeStruct
    pub additional_buffer: Bytes,          // bytes
    pub is_disabled: bool,                 // bool
}

// ========================================
// AssetDefinition
// ========================================

#[contracttype]
#[derive(Clone)]
pub struct AssetDefinition {
    pub id: u64,
    pub name: String,
    pub description: String,
    pub contract_type: u32,         // uint8 → u32/u16 ok
    pub is_aggregated: bool,
    pub status: AssetStatus,

    pub cut: u64,
    pub limit: u64,

    pub token: Option<Address>,
    pub issuer: Option<Address>,
    pub reward_distributor: Option<Address>,
    pub oracle: Option<Address>,
    pub vault: Option<Address>,

    pub deposit_fees: u64,
    pub withdraw_fees: u64,
    pub yield_fees: u64,
    pub insurance_fees: u64,

    pub duration: u64,
    pub yield_duration: u64,

    pub additional_buffer: Bytes,
}

// ========================================
// stakingStruct → StakingStruct
// ========================================

#[contracttype]
#[derive(Clone)]
pub struct StakingStruct {
    pub balance: u64,
    pub reward_index: u64,
    pub earned: u64,
    pub is_active: bool,
}

// ========================================
// VaultStruct
// ========================================

#[contracttype]
#[derive(Clone)]
pub struct VaultStruct {
    pub deposit_fees: u64,
    pub withdraw_fees: u64,
    pub insurance_fees: u64,
    pub yield_fees: u64,

    pub cumulative_hair_cut_value: u64,
    pub deposit_value_usd: u64,

    pub asset_deposit_gross: u64,
    pub asset_deposit_net: u64,
}
