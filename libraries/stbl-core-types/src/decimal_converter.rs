use soroban_sdk::{panic_with_error, Env};

use crate::errors::CustomContractError;

pub struct DecimalConverter;

impl DecimalConverter {
    /// Convert amount from source decimals to target decimals
    pub fn convert_decimals(amount: u128, source_decimals: u32, target_decimals: u32) -> u128 {
        if source_decimals == target_decimals {
            return amount;
        }

        if source_decimals > target_decimals {
            // Reduce precision
            let diff = source_decimals - target_decimals;
            return amount / 10u128.pow(diff);
        } else {
            // Increase precision
            let diff = target_decimals - source_decimals;
            return amount.saturating_mul(10u128.pow(diff));
        }
    }

    /// Safe decimal conversion with explicit overflow check
    pub fn safe_convert_decimals(
        amount: u128,
        source_decimals: u32,
        target_decimals: u32,
    ) -> Result<u128, &'static str> {
        if source_decimals == target_decimals {
            return Ok(amount);
        }

        if source_decimals > target_decimals {
            // Reduce precision
            let diff = source_decimals - target_decimals;
            return Ok(amount / 10u128.pow(diff));
        } else {
            // Increase precision with overflow check
            let diff = target_decimals - source_decimals;

            let multiplier = 10u128.pow(diff);

            if amount > (u128::MAX / multiplier) {
                return Err("Decimal conversion would cause overflow");
            }

            return Ok(amount * multiplier);
        }
    }

    /// Normalize token amount to 18 decimals
    pub fn normalize_to_decimals_18(amount: u128, token_decimals: u32) -> u128 {
        Self::convert_decimals(amount, token_decimals, 18)
    }

    /// Convert 18 decimal amount back to token-specific decimals
    pub fn convert_from_18_decimals(amount: u128, token_decimals: u32) -> u128 {
        Self::convert_decimals(amount, 18, token_decimals)
    }

    pub fn convert_to_i128(env: &Env, value: u128) -> i128 {
        if value > i128::MAX as u128 {
            panic_with_error!(&env, CustomContractError::ValueOverflow);
        }
        value as i128
    }

    pub fn convert_to_u128(env: &Env, value: i128) -> u128 {
        match value.try_into() {
            Ok(value) => value,
            Err(_) => panic_with_error!(&env, CustomContractError::ValueUnderFlow),
        }
    }

    pub fn add_u128(env: &Env, a: u128, b: u128) -> u128 {
        match a.checked_add(b) {
            Some(value) => value,
            None => panic_with_error!(&env, CustomContractError::ValueOverflow),
        }
    }

    pub fn subtract_u128(env: &Env, a: u128, b: u128) -> u128 {
        match a.checked_sub(b) {
            Some(value) => value,
            None => panic_with_error!(&env, CustomContractError::ValueOverflow),
        }
    }
}
