#![no_std]

pub mod asset_definition;
pub mod decimal_converter;
pub mod errors;
pub mod utils;

pub const DEFAULT_ADMIN_ROLE: &str = "DEFAULT_ADMIN_ROLE";
pub const BRIDGE_ROLE: &str = "BRIDGE_ROLE";
pub const PAUSE_ROLE: &str = "PAUSE_ROLE";
pub const MINTER_ROLE: &str = "MINTER_ROLE";
pub const LIST_MANAGER_ROLE: &str = "LIST_MANAGER_ROLE";
pub const REGISTER_ROLE: &str = "REGISTER_ROLE";
pub const UPGRADER_ROLE: &str = "UPGRADER_ROLE";
pub const EMERGENCY_ROLE: &str = "EMERGENCY_ROLE";
pub const SPLITTER_ROLE: &str = "YLD_SPLITTER_ROLE";
pub const YD_ROLE: &str = "YIELD_DISTRIBUTOR_ROLE";
pub const ISSUER_ROLE: &str = "ISSUER_ROLE";
pub const EXECUTOR_ROLE: &str = "EXECUTOR_ROLE";
