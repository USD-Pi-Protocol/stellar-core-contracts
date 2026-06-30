use soroban_sdk::contracterror;

#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum CustomContractError {
    // 340-359 => Yld Lifecycle & State
    YldNotFound = 340,
    YldDisabled = 341,
    YldAlreadyDisabled = 342,
    YldTransferDisabled = 343,
    YldNotOwner = 344,
    YldAlreadyEnabled = 345,
    UnauthorizedCaller = 346,
}
