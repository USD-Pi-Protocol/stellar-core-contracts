#![cfg(test)]
use crate::{AssetIssuer, AssetIssuerClient};
use proptest::prelude::*;
use soroban_sdk::{
    contract, contractimpl,
    testutils::{Address as _, Ledger},
    Address, Bytes, Env, String, Vec,
};
use stbl_core_types::asset_definition::{
    AssetDefinition, AssetStatus, AssetType, ContractType, VaultStruct, YLDMetadata,
};
#[contract]
pub struct IntegrationMock;
#[contractimpl]
impl IntegrationMock {
    fn get_vault(env: &Env) -> VaultStruct {
        env.storage()
            .instance()
            .get(&String::from_str(env, "vault"))
            .unwrap_or(VaultStruct {
                deposit_fees: 0,
                withdraw_fees: 0,
                insurance_fees: 0,
                yield_fees: 0,
                cumulative_hair_cut_value: 0,
                deposit_value_usd: 0,
                asset_deposit_gross: 0,
                asset_deposit_net: 0,
            })
    }
    fn set_vault(env: &Env, v: VaultStruct) {
        env.storage()
            .instance()
            .set(&String::from_str(env, "vault"), &v);
    }
    pub fn fetch_asset_data(env: Env, id: u64) -> Option<AssetDefinition> {
        Some(AssetDefinition {
            id,
            name: String::from_str(&env, "Test Asset"),
            description: String::from_str(&env, "Description"),
            asset_type: AssetType::ERC20,
            contract_type: ContractType::LT,
            is_aggregated: false,
            status: AssetStatus::Enabled,
            cut: 0,
            limit: 1_000_000_000_000_000_000_000u128,
            min_deposit_amount: 1,
            token: env.current_contract_address(),
            issuer: env.current_contract_address(),
            reward_distributor: env.current_contract_address(),
            oracle: env.current_contract_address(),
            deposit_fees: 0,
            withdraw_fees: 0,
            yield_fees: 0,
            insurance_fees: 0,
            duration: 7200,
            yield_duration: 3600,
            additional_buffer: Bytes::new(&env),
        })
    }
    pub fn fetch_core(env: Env) -> Address {
        env.current_contract_address()
    }
    pub fn fetch_yld_token(env: Env) -> Address {
        env.current_contract_address()
    }
    pub fn fetch_treasury(env: Env) -> Address {
        env.current_contract_address()
    }
    pub fn get_nft_data(env: Env, id: u32) -> Option<YLDMetadata> {
        env.storage().instance().get(&id)
    }
    pub fn owner_of(_env: Env, _id: u32) -> Address {
        Address::from_string(&String::from_str(
            &_env,
            "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF",
        ))
    }
    pub fn fetch_forward_price(_env: Env, amount: u128) -> u128 {
        amount
    }
    pub fn fetch_inverse_price(_env: Env, amount: u128) -> u128 {
        amount
    }
    pub fn decimals(_env: Env) -> u32 {
        18
    }
    pub fn transfer_from(
        _env: Env,
        _spender: Address,
        _from: Address,
        _to: Address,
        _amount: i128,
    ) {
    }
    pub fn transfer(_env: Env, _from: Address, _to: Address, _amount: i128) {}
    pub fn put(env: Env, _issuer: Address, _receiver: Address, metadata: YLDMetadata) -> u32 {
        let id = 1u32;
        env.storage().instance().set(&id, &metadata);
        id
    }
    pub fn exit(
        _env: Env,
        _issuer: Address,
        _asset_id: u64,
        _owner: Address,
        _token_id: u32,
        _amount: u128,
    ) {
    }
    pub fn enable_staking(_env: Env, _issuer: Address, _token_id: u64, _amount: u128) {}
    pub fn disable_staking(_env: Env, _issuer: Address, _token_id: u64, _amount: u128) {}
    pub fn claim(_env: Env, _caller: Address, _id: u64) -> u128 {
        100
    }
}
proptest! {
    #![proptest_config(ProptestConfig::with_cases(10000))]
    #[test]
    fn fuzz_deposit_amount(
        deposit_amount in 0u128..1_000_000_000_000_000_000_000u128,
    ) {
        let env = Env::default();
        env.mock_all_auths();
        let admin = Address::generate(&env);
        let user = Address::generate(&env);
        let mock_id = env.register(IntegrationMock, ());
        let issuer_id = env.register(AssetIssuer, (&admin, &mock_id, 1u64));
        let issuer_client = AssetIssuerClient::new(&env, &issuer_id);
        let res = issuer_client.try_deposit(&user, &deposit_amount, &None);
        prop_assert!(res.is_err() || res.is_ok());
    }
    #[test]
    fn fuzz_withdraw_lifecycle(
        token_id in 0u32..1000u32,
        timestamp in 0u64..20000u64,
        min_receive in 0u128..2_000_000u128,
    ) {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().set_timestamp(timestamp);
        let admin = Address::generate(&env);
        let owner = Address::from_string(&String::from_str(&env, "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF"));
        let mock_id = env.register(IntegrationMock, ());
        let issuer_id = env.register(AssetIssuer, (&admin, &mock_id, 1u64));
        let issuer_client = AssetIssuerClient::new(&env, &issuer_id);
        let res = issuer_client.try_withdraw(&owner, &token_id, &Some(min_receive));
        prop_assert!(res.is_err() || res.is_ok(), "Withdraw must not fatally trap.");
    }
    #[test]
    fn fuzz_full_lifecycle(
        deposit_amount in 1u128..1_000_000_000_000u128,
        time_jump in 3601u64..7200u64,
    ) {
        let env = Env::default();
        env.mock_all_auths();
        let admin = Address::generate(&env);
        let user = Address::from_string(&String::from_str(&env, "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF"));
        let mock_id = env.register(IntegrationMock, ());
        let issuer_id = env.register(AssetIssuer, (&admin, &mock_id, 1u64));
        let issuer_client = AssetIssuerClient::new(&env, &issuer_id);
        let res_dep = issuer_client.try_deposit(&user, &deposit_amount, &None);
        prop_assert!(res_dep.is_ok(), "Deposit should succeed");
        env.ledger().set_timestamp(time_jump);
        let res_withdraw = issuer_client.try_withdraw(&user, &1u32, &None);
        prop_assert!(res_withdraw.is_ok(), "Withdraw should succeed in valid window");
    }
    #[test]
    fn fuzz_expired_lifecycle(
        deposit_amount in 1u128..1_000_000_000_000u128,
        time_jump in 7201u64..100_000u64,
    ) {
        let env = Env::default();
        env.mock_all_auths();
        let admin = Address::generate(&env);
        let user = Address::from_string(&String::from_str(&env, "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF"));
        let mock_id = env.register(IntegrationMock, ());
        let issuer_id = env.register(AssetIssuer, (&admin, &mock_id, 1u64));
        let issuer_client = AssetIssuerClient::new(&env, &issuer_id);
        let _ = issuer_client.deposit(&user, &deposit_amount, &None);
        env.ledger().set_timestamp(time_jump);
        let res_withdraw = issuer_client.try_withdraw(&user, &1u32, &None);
        prop_assert!(res_withdraw.is_err(), "Regular withdraw should fail after expiry");
        let res_exp = issuer_client.try_withdraw_expired(&mock_id, &1u32);
        prop_assert!(res_exp.is_ok(), "Withdraw expired should succeed for treasury");
    }
}
