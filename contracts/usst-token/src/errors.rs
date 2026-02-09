use soroban_sdk::contracterror;

#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum CustomContractError {
    // 300-319 => Usst Lifecycle & State
    MaxCapReached = 300,
    AccountBlacklisted = 301,
    AlreadyBlackListed = 302,
    AlreadyUnBlackListed = 303,
}
