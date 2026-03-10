use soroban_sdk::contracterror;

#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum CustomContractError {
    // 11–20 => Math Errors
    InvalidI128Value = 11,
    ValueOverflow = 12,
}
