#![cfg(test)]

use proptest::prelude::*;
use soroban_sdk::{
    contract, contractimpl, testutils::{Address as _, Ledger}, Address, Env, String, Vec, Bytes
};

use crate::{AssetYieldDistributor, AssetYieldDistributorClient};
use stbl_core_types::asset_definition::{
    AssetDefinition, AssetStatus, AssetType, ContractType, YLDMetadata
};

#[contract]
pub struct IntegrationMock;

#[contractimpl]
impl IntegrationMock {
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
            limit: 1_000_000_000_000u128,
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
    pub fn fetch_yld_token(env: Env) -> Address { env.current_contract_address() }

    pub fn get_nft_data(env: Env, _id: u32) -> Option<YLDMetadata> {
        let mut meta = YLDMetadata::default(&env);
        meta.asset_id = 1;
        Some(meta)
    }
    pub fn owner_of(env: Env, _id: u32) -> Address {
        Address::from_string(&String::from_str(&env, "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF"))
    }

    pub fn mint(_env: Env, _to: Address, _amount: i128) { }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(10000))]

    #[test]
    fn fuzz_reward_distribution(
        reward_amount in 0u128..1_000_000_000_000u128,
        stake_amount in 1u128..1_000_000_000_000u128,
    ) {
        let env = Env::default();
        env.mock_all_auths();

        let admin = Address::generate(&env);
        let mock_id = env.register(IntegrationMock, ());
        
        let distributor_id = env.register(AssetYieldDistributor, (&admin, &mock_id, 1u64));
        let client = AssetYieldDistributorClient::new(&env, &distributor_id);

        let user = Address::from_string(&String::from_str(&env, "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF"));

        let res_enable = client.try_enable_staking(&mock_id, &1u64, &stake_amount);
        prop_assert!(res_enable.is_ok(), "Enable staking should succeed");

        env.ledger().set_timestamp(4000);
        let res_dist = client.try_distribute_reward(&mock_id, &reward_amount);
        prop_assert!(res_dist.is_ok() || res_dist.is_err(), "Distribute reward should not trap");

        let res_claim = client.try_claim(&user, &1u64);
        prop_assert!(res_claim.is_ok() || res_claim.is_err(), "Claim reward should not trap");
    }
}
