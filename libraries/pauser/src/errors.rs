use soroban_sdk::contracterror;

#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum CustomContractError {
    // 051–060 => Pauser
    AlreadyInitialized = 051,
    Paused = 052,
    UnPaused = 053,
}
