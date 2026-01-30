use soroban_sdk::{Address, Env, String};

use stbl_core_types::UPGRADER_ROLE;

use crate::{AssetOracle, AssetOracleClient};

pub const ADMIN: &str = "GABE6NH6YU2TQWQGKPHBQ52F5YTT5LZCML6OSK7FTE4Q2BXI3D4KGCLL";
pub const RWA_ORACLE: &str = "CCQSMLMMROOHOUOE3UG3ANVBMS3FAIIJE7H22SYESCDD57TDCNUX4DX2";
pub const UNAUTHORIZED_USER: &str = "GDFRU4RUDYDHREKKPVQ7YFQ7PB5RZC3I2K2NMHF4NXDVWGGFUGCNOIF5";

#[test]
fn test_asset_oracle_upgrade_call() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::from_str(&env, ADMIN);
    let rwa_oracle = Address::from_str(&env, RWA_ORACLE);
    let unauthorized_user = Address::from_str(&env, UNAUTHORIZED_USER);
    let init_price_decimal: u32 = 1;
    let init_price_threshold: u64 = 1;

    let oracle = env.register(
        AssetOracle,
        (
            admin.clone(),
            rwa_oracle.clone(),
            &init_price_decimal,
            &init_price_threshold,
        ),
    );
    let oracle_client = AssetOracleClient::new(&env, &oracle);
    assert_eq!(oracle_client.is_enabled(), true);

    const WASM: &[u8] = include_bytes!("../../../wasm32v1-none/release/asset_oracle.wasm");
    let new_wasm_hash = env.deployer().upload_contract_wasm(WASM);

    assert_eq!(
        oracle_client
            .try_upgrade(&unauthorized_user, &new_wasm_hash)
            .is_err(),
        true
    );
    oracle_client.upgrade(&admin, &new_wasm_hash);

    oracle_client.upgrade(&admin, &new_wasm_hash);

    oracle_client.revoke_role(&admin, &admin, &String::from_str(&env, UPGRADER_ROLE));
    assert_eq!(
        oracle_client.try_upgrade(&admin, &new_wasm_hash).is_err(),
        true
    );
}
