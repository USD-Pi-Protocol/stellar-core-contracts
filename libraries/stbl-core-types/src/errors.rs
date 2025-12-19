use soroban_sdk::contracterror;

#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum StblError {
    // =====================================================
    // 100–199 : Authorization & Access Control
    // =====================================================
    UnauthorizedCaller = 100,
    UnauthorizedIssuer = 101,
    MissingRequiredRole = 102,
    AccessDenied = 103,

    // =====================================================
    // 200–299 : Invalid Inputs & Configuration
    // =====================================================
    InvalidAssetSetup = 200,
    InvalidAssetName = 201,
    InvalidAddress = 202,
    InvalidDuration = 203,
    InvalidTreasury = 204,
    InvalidDecimals = 205,
    InvalidAmount = 206,

    // Percentages / Fees / Cuts (basis-points based)
    InvalidPercentage = 210,
    InvalidFee = 211,

    // Flags / Params
    InvalidFlagValue = 220,
    InvalidExtraData = 221,

    // =====================================================
    // 300–399 : Asset Lifecycle & State
    // =====================================================
    SetupAlreadyDone = 300,
    AssetNotActive = 301,
    AssetActive = 302,
    AssetDisabled = 303,
    AssetEnabled = 304,
    AssetNotInitialized = 305,
    AssetAlreadyInitialized = 306,

    // =====================================================
    // 400–499 : Issuance / Vault / Limits
    // =====================================================
    MaxLimitReached = 400,
    DepositLimitReached = 401,
    WithdrawLimitReached = 402,
    InsufficientVaultBalance = 403,
    IssuanceAlreadyDisabled = 404,
    IssuanceAlreadyEnabled = 405,
    IssuanceNotAllowed = 406,

    // =====================================================
    // 500–599 : YLD / NFT Errors
    // =====================================================
    YldDisabled = 500,
    YldNotOwner = 501,
    YldAlreadyEnabled = 502,
    YldAlreadyDisabled = 503,
    YldTransferDisabled = 504,
    YldInvalidAsset = 505,
    YldLockPeriodNotExpired = 506,
    YldYieldPeriodNotReached = 507,

    // =====================================================
    // 600–699 : Blacklist / Compliance
    // =====================================================
    SenderBlacklisted = 600,
    RecipientBlacklisted = 601,
    AccountBlacklisted = 602,
    ComplianceViolation = 603,

    // =====================================================
    // 700–799 : Oracle / Pricing
    // =====================================================
    OracleDisabled = 700,
    OracleStalePrice = 701,
    OracleInvalidPrice = 702,
    OracleThresholdBreached = 703,
    PriceFeedUnavailable = 704,

    // =====================================================
    // 800–899 : Upgrade / Migration
    // =====================================================
    UpgradeUnauthorized = 800,
    UpgradeFailed = 801,
    MigrationNotAllowed = 802,
    VersionMismatch = 803,
}
