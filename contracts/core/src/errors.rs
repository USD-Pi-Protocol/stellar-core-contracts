use soroban_sdk::contracterror;

#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum CustomContractError {
    // 200–209 => Authorization & Access Control
    UnauthorizedCaller = 200,
    UnauthorizedIssuer = 201,

    // 210–230 => Conditional Errors
    AssetNotFound = 210,
    AssetDepositLimitReached = 211,
    AssetNotActive = 212,
}
