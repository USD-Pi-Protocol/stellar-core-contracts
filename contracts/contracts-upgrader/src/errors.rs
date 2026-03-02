use soroban_sdk::contracterror;

#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum CustomContractError {
    // 180-190 => Migration LifeCycle
    InvalidContractName = 180,
    InvalidContractVersion = 181,
}
