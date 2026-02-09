use soroban_sdk::contracterror;

#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum CustomContractError {
    // 320-339 => Stbl Lifecycle & State
    MaxCapReached = 320,
}
