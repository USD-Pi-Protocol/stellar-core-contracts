#[macro_export]
macro_rules! impl_pauser_for {
    ($contract:ident) => {
        #[soroban_sdk::contractimpl]
        impl $contract {
            // ---------- Pauser ----------
            pub fn pause(env: soroban_sdk::Env, caller: soroban_sdk::Address) -> bool {
                caller.require_auth();
                $crate::Pauser::pause(&env, &caller);
                true
            }

            pub fn unpause(env: soroban_sdk::Env, caller: soroban_sdk::Address) -> bool {
                caller.require_auth();
                $crate::Pauser::unpause(&env, &caller);
                true
            }

            pub fn is_paused(env: soroban_sdk::Env) -> bool {
                $crate::Pauser::is_paused(&env)
            }
        }
    };

    ($contract:ident, $role:expr) => {
        #[soroban_sdk::contractimpl]
        impl $contract {
            // ---------- Pauser ----------
            pub fn pause(env: soroban_sdk::Env, caller: soroban_sdk::Address) -> bool {
                caller.require_auth();
                AccessControl::require_role(&env, &caller, &String::from_str(&env, $role));
                $crate::Pauser::pause(&env, &caller);
                true
            }

            pub fn unpause(env: soroban_sdk::Env, caller: soroban_sdk::Address) -> bool {
                caller.require_auth();
                AccessControl::require_role(&env, &caller, &String::from_str(&env, $role));
                $crate::Pauser::unpause(&env, &caller);
                true
            }

            pub fn is_paused(env: soroban_sdk::Env) -> bool {
                $crate::Pauser::is_paused(&env)
            }
        }
    };
}
