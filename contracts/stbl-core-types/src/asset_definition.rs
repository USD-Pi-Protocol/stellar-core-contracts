#![no_std]

use soroban_sdk::{Address, Bytes, Env, String};
use crate::core_types::{AssetDefinition, AssetStatus, FEES_CONSTANT};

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
    pub fn calculate_yield_fee(
        _env: &Env,
        asset: &AssetDefinition,
        amount: u64,
    ) -> (u64, u64) {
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
            0 => String::from_slice(env, "ERC20"),
            1 => String::from_slice(env, "ERC721"),
            2 => String::from_slice(env, "Custom"),
            _ => String::from_slice(env, "Unknown"),
        }
    }
}
