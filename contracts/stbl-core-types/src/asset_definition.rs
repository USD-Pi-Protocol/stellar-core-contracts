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
    pub deposit_fee: u64,    // uint256
    pub hair_cut: u64,       // uint256
    pub withdraw_fee: u64,   // uint256
    pub insurance_fee: u64,  // uint256
    pub duration: u64,       // uint256 (seconds)
    pub yield_duration: u64, // uint256 (seconds)
}

// ========================================
//  YLD_Metadata
// ========================================

#[contracttype]
#[derive(Clone)]
pub struct YLDMetadata {
    pub asset_id: u64,                   // uint256
    pub uri: String,                     // string
    pub asset_value: u64,                // uint256
    pub stable_value_gross: u64,         // uint256
    pub stable_value_net: u64,           // uint256
    pub deposit_timestamp: u64,          // uint256
    pub deposit_fee_amount: u64,         // uint256
    pub haircut_amount: u64,             // uint256
    pub haircut_amount_asset_value: u64, // uint256
    pub withdraw_fee_amount: u64,        // uint256
    pub insurance_fee_amount: u64,       // uint256
    pub fees: FeeStruct,                 // FeeStruct
    pub additional_buffer: Bytes,        // bytes
    pub is_disabled: bool,               // bool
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
    pub contract_type: u32, // uint8 → u32/u16 ok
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

pub struct AssetDefinitionLib;

impl AssetDefinitionLib {
    /// Check if an asset definition is valid
    pub fn is_valid(_env: &Env, asset: &AssetDefinition) -> bool {
        asset.id != 0
            && asset.name.len() > 0
            && asset.token.is_some()
            && asset.issuer.is_some()
            && asset.reward_distributor.is_some()
            && asset.vault.is_some()
    }

    /// Check if an asset is active (ENABLED)
    pub fn is_active(_env: &Env, asset: &AssetDefinition) -> bool {
        asset.status == AssetStatus::Enabled
    }

    /// Calculate yield fees: returns (net_amount, yield_fee)
    pub fn calculate_yield_fee(_env: &Env, asset: &AssetDefinition, amount: u64) -> (u64, u64) {
        let fee = (amount.saturating_mul(asset.yield_fees)) / FEES_CONSTANT;
        let net = amount.saturating_sub(fee);
        (net, fee)
    }

    /// Check if account matches token address
    pub fn is_token(_env: &Env, asset: &AssetDefinition, account: &Address) -> bool {
        match &asset.token {
            Some(addr) => addr == account,
            None => false,
        }
    }

    /// Check if account matches vault address
    pub fn is_vault(_env: &Env, asset: &AssetDefinition, account: &Address) -> bool {
        match &asset.vault {
            Some(addr) => addr == account,
            None => false,
        }
    }

    /// Check if account matches issuer address
    pub fn is_issuer(_env: &Env, asset: &AssetDefinition, account: &Address) -> bool {
        match &asset.issuer {
            Some(addr) => addr == account,
            None => false,
        }
    }

    /// Check if account matches reward distributor address
    pub fn is_distributor(_env: &Env, asset: &AssetDefinition, account: &Address) -> bool {
        match &asset.reward_distributor {
            Some(addr) => addr == account,
            None => false,
        }
    }

    /// Get contract type as string ("ERC20", "ERC721", "Custom", "Unknown")
    pub fn get_contract_type_string(env: &Env, asset: &AssetDefinition) -> String {
        match asset.contract_type {
            0 => String::from_str(env, "ERC20"),
            1 => String::from_str(env, "ERC721"),
            2 => String::from_str(env, "Custom"),
            _ => String::from_str(env, "Unknown"),
        }
    }
}
