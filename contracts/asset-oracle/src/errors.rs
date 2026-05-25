use soroban_sdk::contracterror;

#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum CustomContractError {
    // 500–550 => Oracle State & Access Control
    UnauthorizedCaller = 500,

    OracleDisabled = 501,
    OracleStalePrice = 502,
    OracleInvalidPrice = 503,
    OracleThresholdBreached = 504,
    PriceFeedUnavailable = 505,
    OracleAlreadyEnabled = 506,
    OracleAlreadyDisabled = 507,
    OracleFutureTimestamp = 508,
    OracleInvalidDecimals = 509,
    OracleInvalidThreshold = 510,
}
