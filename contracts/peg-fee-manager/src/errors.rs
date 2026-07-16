use soroban_sdk::contracterror;

#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum CustomContractError {
    // 120-149 => Invalid Inputs & Configuration
    InvalidFeePercentage = 125,
    InvalidRegisterAddress = 126,
}
