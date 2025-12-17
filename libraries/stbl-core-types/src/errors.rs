use soroban_sdk::contracterror;

#[contracterror]
#[derive(Clone)]
#[repr(u32)]
pub enum StblError {
    // Unauthorized
    UnauthorizedCaller = 100,
    UnauthorizedIssuer = 101,

    // Invalid inputs
    InvalidAssetSetup = 102,
    InvalidAssetName = 103,
    InvalidAddress = 104,
    InvalidDuration = 105,
    InvalidTreasury = 106,

    // Invalid percentage / cut / fee
    // InvalidCutPercentage((u64)) = 107,
    // InvalidFeePercentage(u64) = 108,

    // Invalid flags
    // InvalidFlagValue(u32) = 109,

    // Asset states
    SetupAlreadyDone = 110,
    AssetNotActive = 111,
    AssetActive = 112,
    // AssetDisabled(u64) = 113,
    // AssetEnabled(u64) = 114,
    MaxLimitReached = 115,
    // Issuance state
    // IssuanceAlreadyDisabled(u64) = 116,
    // IssuanceAlreadyEnabled(u64) = 117,

    // YLD state
    // YldDisabled(u64) = 118,
    // YldNotOwner(u64) = 119,
    // YldAlreadyEnabled(u64) = 120,
    // YldAlreadyDisabled(u64) = 121,
    // YldTransferDisabled(u64) = 122,

    // Blacklisting
    // UsstSenderBlacklisted(Address) = 123,
    // UsstRecipientBlacklisted(Address) = 124,
}

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum StblError1 {
    /// Indicates an error related to the current balance of account from which
    /// tokens are expected to be transferred.
    InsufficientBalance = 100,
    /// Indicates a failure with the allowance mechanism when a given spender
    /// doesn't have enough allowance.
    InsufficientAllowance = 101,
    /// Indicates an invalid value for `live_until_ledger` when setting an
    /// allowance.
    InvalidLiveUntilLedger = 102,
    /// Indicates an error when an input that must be >= 0
    LessThanZero = 103,
    /// Indicates overflow when adding two values
    MathOverflow = 104,
    /// Indicates access to uninitialized metadata
    UnsetMetadata = 105,
    /// Indicates that the operation would have caused `total_supply` to exceed
    /// the `cap`.
    ExceededCap = 106,
    /// Indicates the supplied `cap` is not a valid cap value.
    InvalidCap = 107,
    /// Indicates the Cap was not set.
    CapNotSet = 108,
    /// Indicates the SAC address was not set.
    SACNotSet = 109,
    /// Indicates a SAC address different than expected.
    SACAddressMismatch = 110,
    /// Indicates a missing function parameter in the SAC contract context.
    SACMissingFnParam = 111,
    /// Indicates an invalid function parameter in the SAC contract context.
    SACInvalidFnParam = 112,
    /// The user is not allowed to perform this operation
    UserNotAllowed = 113,
    /// The user is blocked and cannot perform this operation
    UserBlocked = 114,
}
