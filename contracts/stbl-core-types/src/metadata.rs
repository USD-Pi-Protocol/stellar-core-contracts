#![no_std]

use soroban_sdk::{Env};
use crate::core_types::{YLDMetadata, FEES_CONSTANT};

pub struct MetadataLib;

impl MetadataLib {
    /// Check if YLD metadata is valid
    pub fn is_valid(_env: &Env, data: &YLDMetadata) -> bool {
        data.asset_id != 0 && data.is_disabled == false
    }

    /// Calculate deposit, haircut, insurance, withdraw fees
    /// (same logic as Solidity version)
    pub fn calculate_deposit_fees(env: &Env, mut data: YLDMetadata) -> YLDMetadata {
        // NOTE: all values are u64 in Soroban
        let gross = data.stable_value_gross;

        // Equivalent to:
        // data.depositfeeAmount = (gross * fee.depositFee) / FEES_CONSTANT
        data.deposit_fee_amount =
            (gross * data.fees.deposit_fee) / FEES_CONSTANT;

        data.haircut_amount =
            (gross * data.fees.hair_cut) / FEES_CONSTANT;

        data.insurance_fee_amount =
            (gross * data.fees.insurance_fee) / FEES_CONSTANT;

        data.withdraw_fee_amount =
            (gross * data.fees.withdraw_fee) / FEES_CONSTANT;

        // Return updated metadata
        data
    }
}
