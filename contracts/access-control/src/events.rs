use soroban_sdk::{contractevent, Address, String};

#[contractevent]
#[derive(Clone)]
pub struct RoleAdminChanged {
    pub role: String,
    pub previous_admin_role: String,
    pub new_admin_role: String,
}

#[contractevent]
#[derive(Clone)]
pub struct RoleGranted {
    pub role: String,
    pub caller: Address,
    pub account: Address,
}

#[contractevent]
#[derive(Clone)]
pub struct RoleRevoked {
    pub role: String,
    pub caller: Address,
    pub account: Address,
}
