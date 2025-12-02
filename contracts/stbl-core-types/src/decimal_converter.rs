#![no_std]

use soroban_sdk::{Env};

pub struct DecimalConverter;

impl DecimalConverter {
    /// Convert amount from source decimals to target decimals
    pub fn convert_decimals(
        _env: &Env,
        amount: u64,
        source_decimals: u32,
        target_decimals: u32,
    ) -> u64 {
        if source_decimals == target_decimals {
            return amount;
        }

        if source_decimals > target_decimals {
            // Reduce precision
            let diff = source_decimals - target_decimals;
            return amount / 10u64.pow(diff);
        } else {
            // Increase precision
            let diff = target_decimals - source_decimals;
            return amount.saturating_mul(10u64.pow(diff));
        }
    }

    /// Safe decimal conversion with explicit overflow check
    pub fn safe_convert_decimals(
        _env: &Env,
        amount: u64,
        source_decimals: u32,
        target_decimals: u32,
    ) -> Result<u64, &'static str> {
        if source_decimals == target_decimals {
            return Ok(amount);
        }

        if source_decimals > target_decimals {
            // Reduce precision
            let diff = source_decimals - target_decimals;
            return Ok(amount / 10u64.pow(diff));
        } else {
            // Increase precision with overflow check
            let diff = target_decimals - source_decimals;

            let multiplier = 10u64.pow(diff);

            if amount > (u64::MAX / multiplier) {
                return Err("Decimal conversion would cause overflow");
            }

            return Ok(amount * multiplier);
        }
    }

    /// Normalize token amount to 18 decimals
    pub fn normalize_to_decimals_18(
        env: &Env,
        amount: u64,
        token_decimals: u32,
    ) -> u64 {
        Self::convert_decimals(env, amount, token_decimals, 18)
    }

    /// Convert 18 decimal amount back to token-specific decimals
    pub fn convert_from_18_decimals(
        env: &Env,
        amount: u64,
        token_decimals: u32,
    ) -> u64 {
        Self::convert_decimals(env, amount, 18, token_decimals)
    }
}
