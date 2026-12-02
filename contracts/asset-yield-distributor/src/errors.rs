use soroban_sdk::contracterror;

#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum CustomContractError {
    // 600–650 => Oracle State & Access Control
    UnauthorizedCaller = 600,

    AssetNotFound = 601,
    AssetNotActive = 602,

    UnclaimedRewardsExist = 603,
    VaultBalanceLow = 604,

    YldMetadataNotFound = 605,
    YldDisabled = 606,
    YldYieldDurationNotReached = 607,
    NoExcessRewards = 608,
    StakingBlocked = 609,
    StakingAlreadyBlocked = 610,
    StakingNotBlocked = 611,
}
