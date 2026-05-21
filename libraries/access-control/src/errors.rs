use soroban_sdk::contracterror;

#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum AcessControlError {
    // 001–010 => Access Control
    AlreadyInitialized = 001,
    MissingRole = 002,
}
