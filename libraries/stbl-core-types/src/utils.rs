use soroban_sdk::{Env, IntoVal, Val};

/// Centralized TTL policy for the entire protocol
pub struct TtlConfig;
pub const INSTANCE_THRESHOLD: u32 = 100_000; // ~6 days (safe)
pub const INSTANCE_EXTEND_TO: u32 = 500_000; // ~30 days (safe)

pub const PERSISTENT_THRESHOLD: u32 = 500_000; // ~30 days (safe)
pub const PERSISTENT_EXTEND_TO: u32 = 2500_000; // ~150 days (safe)

/// Extend TTL for a **persistent storage key**
#[inline(always)]
pub fn touch_persistent<K>(env: &Env, key: &K)
where
    K: IntoVal<Env, Val>,
{
    env.storage()
        .persistent()
        .extend_ttl(key, PERSISTENT_THRESHOLD, PERSISTENT_EXTEND_TO);
}

/// Extend TTL for **instance storage**
#[inline(always)]
pub fn touch_instance(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(INSTANCE_THRESHOLD, INSTANCE_EXTEND_TO);
}
