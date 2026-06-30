use soroban_sdk::contracterror;

#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum UsdyOracleError {
    // 500–550 => Oracle State & Access Control
    UnauthorizedCaller = 520,

    InvalidPrice = 521,
    InvalidDecimal = 522,
    InvalidDeviation = 523,
    InvalidAge = 524,
}
