use soroban_sdk::contracterror;

#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum CustomContractError {
    // 400-420 => Asset LifeCycle & Access Control
    InvalidUpgrader = 400,
    InvalidTreasury = 401,

    InvalidAsset = 402,
    AssetNotFound = 403,
    AssetNotActive = 404,
    AssetIsActive = 405,

    MinDepositAmount = 406,
    SlippageExceeded = 407,
    InsufficientVaultValue = 408,

    WithdrawExpiredNotAllowed = 409,
    WithdrawalDurationNotReached = 410,

    YldDisabled = 411,
    YieldDurationNotReached = 412,
    WithdrawalDurationExceeded = 413,

    ZeroWithdrawalFees = 414,

    InvalidContractType = 415,
    UncollectedFeesExist = 416,
    UnauthorizedCaller = 417,
    IncorrectDepositAmount = 418,
    AssetIsNotInEmergencyStop = 419,
    StakingValueMismatch = 420,
}
