#![no_std]

use soroban_sdk::{contracttype, Address};

#[contracttype]
#[derive(Clone)]
pub enum StblError {
    // Unauthorized
    UnauthorizedCaller,
    UnauthorizedIssuer,

    // Invalid inputs
    InvalidAssetSetup,
    InvalidAssetName,
    InvalidAddress,
    InvalidDuration,
    InvalidTreasury,

    // Invalid percentage / cut / fee
    InvalidCutPercentage(u64),
    InvalidFeePercentage(u64),

    // Invalid flags
    InvalidFlagValue(u32),

    // Asset states
    SetupAlreadyDone,
    AssetNotActive,
    AssetActive,
    AssetDisabled(u64),
    AssetEnabled(u64),
    MaxLimitReached,

    // Issuance state
    IssuanceAlreadyDisabled(u64),
    IssuanceAlreadyEnabled(u64),

    // YLD state
    YldDisabled(u64),
    YldNotOwner(u64),
    YldAlreadyEnabled(u64),
    YldAlreadyDisabled(u64),
    YldTransferDisabled(u64),

    // Blacklisting
    UsstSenderBlacklisted(Address),
    UsstRecipientBlacklisted(Address),
}
