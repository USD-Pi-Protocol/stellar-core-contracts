use soroban_sdk::contracterror;

#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum CustomContractError {
    // 700-749 => YLD Split & Merge LifeCycle & Access Control
    InvalidUpgrader = 700,

    InvalidSplitCount = 701,
    InvalidSplittedNftValue = 702,
    InvalidSplitLogic = 703,
    InvalidSplitRatio = 704,
    InvalidYldOwner = 705,

    AssetNotFound = 706,
    AssetNotActive = 707,
}
