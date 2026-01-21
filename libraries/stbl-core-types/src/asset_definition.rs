use soroban_sdk::{contracttype, Address, Bytes, Env, String};

// Equivalent to `uint256 constant FEES_CONSTANT = 10 ** 9;`
pub const FEES_CONSTANT: u128 = 1_000_000_000;

// ========================================
//  AssetStatus Enum
// ========================================
#[contracttype]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetStatus {
    Inactive,
    Initialized,
    Enabled,
    Disabled,
    EmergencyStop,
}

// ========================================
//  AssetType Enum
// ========================================
#[contracttype]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetType {
    ERC20,
    ERC721,
    Unknown,
}

// ========================================
//  ContractType Enum
// ========================================
#[contracttype]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContractType {
    LT,
    PT,
    Unknown,
}

impl AssetType {
    pub fn from_code(asset_type: u32) -> Self {
        match asset_type {
            1 => AssetType::ERC20,
            2 => AssetType::ERC721,
            _ => AssetType::Unknown,
        }
    }

    pub fn get_code(&self) -> u32 {
        match self {
            AssetType::ERC20 => 1,
            AssetType::ERC721 => 2,
            _ => u32::MAX,
        }
    }

    pub fn get_string_type(&self, env: &Env) -> String {
        match self {
            AssetType::ERC20 => String::from_str(env, "ERC20"),
            AssetType::ERC721 => String::from_str(env, "ERC721"),
            AssetType::Unknown => String::from_str(env, "Unknown"),
        }
    }
}

impl ContractType {
    pub fn from_code(contract_type: u32) -> Self {
        match contract_type {
            1 => ContractType::LT,
            2 => ContractType::PT,
            _ => ContractType::Unknown,
        }
    }

    pub fn get_code(&self) -> u32 {
        match self {
            ContractType::LT => 1,
            ContractType::PT => 2,
            _ => u32::MAX,
        }
    }

    pub fn get_string_type(&self, env: &Env) -> String {
        match self {
            ContractType::LT => String::from_str(env, "LT"),
            ContractType::PT => String::from_str(env, "PT"),
            ContractType::Unknown => String::from_str(env, "Unknown"),
        }
    }
}

// ========================================
//  FeeStruct
// ========================================

#[contracttype]
#[derive(Clone, Default)]
pub struct FeeStruct {
    pub deposit_fee: u128,   // uint256
    pub hair_cut: u128,      // uint256
    pub withdraw_fee: u128,  // uint256
    pub insurance_fee: u128, // uint256
    pub duration: u64,       // uint256 (seconds)
    pub yield_duration: u64, // uint256 (seconds)
}

// ========================================
//  YLD_Metadata
// ========================================

#[contracttype]
#[derive(Clone)]
pub struct YLDMetadata {
    pub asset_id: u64,                    // uint256
    pub uri: String,                      // string
    pub asset_value: u128,                // uint256
    pub stable_value_gross: u128,         // uint256
    pub stable_value_net: u128,           // uint256
    pub deposit_timestamp: u64,           // uint256
    pub deposit_fee_amount: u128,         // uint256
    pub haircut_amount: u128,             // uint256
    pub haircut_amount_asset_value: u128, // uint256
    pub withdraw_fee_amount: u128,        // uint256
    pub insurance_fee_amount: u128,       // uint256
    pub fees: FeeStruct,                  // FeeStruct
    pub additional_buffer: Bytes,         // bytes
    pub is_disabled: bool,                // bool
}

impl YLDMetadata {
    /// default
    pub fn default(env: &Env) -> Self {
        Self {
            asset_id: 0,
            uri: String::from_str(env, ""),
            asset_value: 0,
            stable_value_gross: 0,
            stable_value_net: 0,
            deposit_timestamp: 0,
            deposit_fee_amount: 0,
            haircut_amount: 0,
            haircut_amount_asset_value: 0,
            withdraw_fee_amount: 0,
            insurance_fee_amount: 0,
            fees: FeeStruct::default(),
            additional_buffer: Bytes::new(env),
            is_disabled: false,
        }
    }

    /// Check if YLD metadata is valid
    pub fn is_valid(&self) -> bool {
        self.asset_id != 0 && self.is_disabled == false
    }

    /// Calculate deposit, haircut, insurance, withdraw fees
    /// (same logic as Solidity version)
    pub fn calculate_deposit_fees(mut self) -> YLDMetadata {
        // NOTE: all values are u64 in Soroban
        let gross = self.stable_value_gross;

        self.deposit_fee_amount = (gross * self.fees.deposit_fee) / FEES_CONSTANT;
        self.haircut_amount = (gross * self.fees.hair_cut) / FEES_CONSTANT;
        self.insurance_fee_amount = (gross * self.fees.insurance_fee) / FEES_CONSTANT;
        self.withdraw_fee_amount = (gross * self.fees.withdraw_fee) / FEES_CONSTANT;
        // Return updated metadata
        self
    }
}

// ========================================
// AssetDefinition
// ========================================

#[contracttype]
#[derive(Debug, Clone)]
pub struct AssetDefinition {
    pub id: u64,
    pub name: String,
    pub description: String,
    pub asset_type: AssetType,
    pub contract_type: ContractType,
    pub is_aggregated: bool,
    pub status: AssetStatus,

    pub cut: u128,
    pub limit: u128,

    pub token: Option<Address>,
    pub issuer: Option<Address>,
    pub reward_distributor: Option<Address>,
    pub oracle: Option<Address>,
    pub vault: Option<Address>,

    pub deposit_fees: u128,
    pub withdraw_fees: u128,
    pub yield_fees: u128,
    pub insurance_fees: u128,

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
    pub balance: u128,
    pub reward_index: u128,
    pub earned: u128,
    pub is_active: bool,
}

// ========================================
// VaultStruct
// ========================================

#[contracttype]
#[derive(Clone)]
pub struct VaultStruct {
    pub deposit_fees: u128,
    pub withdraw_fees: u128,
    pub insurance_fees: u128,
    pub yield_fees: u128,

    pub cumulative_hair_cut_value: u128,
    pub deposit_value_usd: u128,

    pub asset_deposit_gross: u128,
    pub asset_deposit_net: u128,
}

impl AssetDefinition {
    /// Check if an asset definition is valid
    pub fn is_valid(&self) -> bool {
        self.id != 0
            && self.name.len() > 0
            && self.token.is_some()
            && self.issuer.is_some()
            && self.reward_distributor.is_some()
            && self.vault.is_some()
    }

    /// Check if an asset is active (ENABLED)
    pub fn is_active(&self) -> bool {
        self.status == AssetStatus::Enabled
    }

    /// Calculate yield fees: returns (net_amount, yield_fee)
    pub fn calculate_yield_fee(&self, amount: u128) -> (u128, u128) {
        let fee = (amount.saturating_mul(self.yield_fees)) / FEES_CONSTANT;
        let net = amount.saturating_sub(fee);
        (net, fee)
    }

    /// Check if account matches token address
    pub fn is_token(&self, account: &Address) -> bool {
        match &self.token {
            Some(addr) => addr == account,
            None => false,
        }
    }

    /// Check if account matches vault address
    pub fn is_vault(&self, account: &Address) -> bool {
        match &self.vault {
            Some(addr) => addr == account,
            None => false,
        }
    }

    /// Check if account matches issuer address
    pub fn is_issuer(&self, account: &Address) -> bool {
        match &self.issuer {
            Some(addr) => addr == account,
            None => false,
        }
    }

    /// Check if account matches reward distributor address
    pub fn is_distributor(&self, account: &Address) -> bool {
        match &self.reward_distributor {
            Some(addr) => addr == account,
            None => false,
        }
    }
}
