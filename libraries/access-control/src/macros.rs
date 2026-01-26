#[macro_export]
macro_rules! impl_access_control_for {
    ($contract:ident) => {
        #[soroban_sdk::contractimpl]
        impl $contract {
            // ---------- Access Control ----------
            pub fn grant_role(
                env: soroban_sdk::Env,
                caller: soroban_sdk::Address,
                account: soroban_sdk::Address,
                role: soroban_sdk::String,
            ) -> bool {
                caller.require_auth();
                $crate::AccessControl::grant_role(&env, &caller, &account, &role);
                true
            }

            pub fn revoke_role(
                env: soroban_sdk::Env,
                caller: soroban_sdk::Address,
                account: soroban_sdk::Address,
                role: soroban_sdk::String,
            ) -> bool {
                caller.require_auth();
                $crate::AccessControl::revoke_role(&env, &caller, &account, &role);
                true
            }

            pub fn renounce_role(
                env: soroban_sdk::Env,
                caller: soroban_sdk::Address,
                account: soroban_sdk::Address,
                role: soroban_sdk::String,
            ) -> bool {
                caller.require_auth();
                $crate::AccessControl::renounce_role(&env, &caller, &account, &role);
                true
            }

            pub fn has_role(
                env: soroban_sdk::Env,
                account: soroban_sdk::Address,
                role: soroban_sdk::String,
            ) -> bool {
                $crate::AccessControl::has_role(&env, &account, &role)
            }

            pub fn get_role_admin(
                env: soroban_sdk::Env,
                role: soroban_sdk::String,
            ) -> soroban_sdk::String {
                $crate::AccessControl::get_role_admin(&env, &role)
            }

            pub fn update_role_admin(
                env: soroban_sdk::Env,
                caller: soroban_sdk::Address,
                role: soroban_sdk::String,
                new_admin: soroban_sdk::String,
            ) -> bool {
                caller.require_auth();
                $crate::AccessControl::update_role_admin(&env, &caller, &role, &new_admin);
                true
            }
        }
    };
}
