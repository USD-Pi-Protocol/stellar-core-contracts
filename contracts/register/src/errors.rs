
use soroban_sdk::contracterror;

#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum StblRegistryError {
    // =====================================================
    // 100–119 : Authorization & Access Control
    // =====================================================
    UnauthorizedCaller          = 100,

    // =====================================================
    // 120–149 : Invalid Inputs & Configuration
    // =====================================================
    AssetNotFound               = 120,
    InvalidAssetName            = 121,
    InvalidAssetDescription     = 122,
    InvalidDuration             = 123,
    InvalidAddress              = 124,
    InvalidFeePercentage        = 125,
    InvalidAddressesArrayLength = 126,
    InvalidFeesArrayLength      = 127,

    // =====================================================
    // 150–179 : Asset Lifecycle & State
    // =====================================================
    SetupAlreadyDone            = 150,
    AssetNotActive              = 151,
    AssetNotEnabled             = 152,
    AssetNotDisabled            = 153,
}