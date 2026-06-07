#![no_std]
use access_control::{impl_access_control_for, AccessControl};
use soroban_sdk::{
    contract, contractimpl, contracttype, panic_with_error, Address, BytesN, Env, String, Vec,
};

use crate::{errors::CustomContractError, events::ContractUpgradedEvent};
use stbl_core_interfaces::{
    access_control::AccessControlClient, asset_issuer::AssetIssuerClient,
    register::StblRegisterClient, yld_splitter::YldSplitterTrait, yld_token::YldTokenClient,
};
use stbl_core_types::{
    asset_definition::{AssetDefinition, YLDMetadata},
    utils::touch_instance,
    UPGRADER_ROLE,
};

pub(crate) mod errors;
pub mod events;
pub mod utils;

/// Internal storage keys
#[derive(Clone)]
#[contracttype]
pub enum DataKey {
    Registry,
}

// ---------- small helpers for storage ----------

fn get_registry(env: &Env) -> Address {
    let key = DataKey::Registry;
    touch_instance(env);
    env.storage().instance().get(&key).unwrap()
}

fn set_registry(env: &Env, address: &Address) {
    let key = DataKey::Registry;
    env.storage().instance().set(&key, address);
    touch_instance(env);
}

// ----------------- main contract -----------------
const CONTRACT_NAME: &str = "STBL_YLD_SPLITTER";
// 1_00_00 => (major, minor, patch)
const CONTRACT_VERSION: u32 = 10001;

#[contract]
pub struct YldSplitter;

#[contractimpl]
impl YldSplitter {
    // ---------- is_setup_done modifier ----------
    fn fetch_asset_data(env: &Env, asset_id: u64) -> AssetDefinition {
        let registry: Address = get_registry(env);
        let stbl_register_client = StblRegisterClient::new(&env, &registry);
        let asset_data_raw: Option<AssetDefinition> =
            stbl_register_client.fetch_asset_data(&asset_id);

        if asset_data_raw.is_none() {
            panic_with_error!(&env, CustomContractError::AssetNotFound);
        }
        asset_data_raw.unwrap()
    }

    fn assert_setup_done(env: &Env, asset_id: u64) -> AssetDefinition {
        let asset_data: AssetDefinition = Self::fetch_asset_data(env, asset_id);
        if !asset_data.is_active() {
            panic_with_error!(&env, CustomContractError::AssetNotActive);
        }
        asset_data
    }

    fn split_yld_nft_by_count(
        env: &Env,
        meta_original: &YLDMetadata,
        min_deposit_amount: u128,
        split_count: u32,
    ) -> Vec<YLDMetadata> {
        if split_count < 2 || split_count > 10 {
            panic_with_error!(env, CustomContractError::InvalidSplitCount);
        }

        let mut new_metadata_array: Vec<YLDMetadata> = Vec::new(env);

        let mut new_metadata: YLDMetadata = meta_original.clone();
        let split_count_as_u128: u128 = u128::from(split_count);
        new_metadata.asset_value /= split_count_as_u128;
        new_metadata.stable_value_gross /= split_count_as_u128;
        new_metadata.stable_value_net /= split_count_as_u128;
        new_metadata.deposit_fee_amount /= split_count_as_u128;
        new_metadata.haircut_amount /= split_count_as_u128;
        new_metadata.haircut_amount_asset_value /= split_count_as_u128;
        new_metadata.withdraw_fee_amount /= split_count_as_u128;
        new_metadata.insurance_fee_amount /= split_count_as_u128;

        if new_metadata.asset_value <= min_deposit_amount {
            panic_with_error!(env, CustomContractError::SplittedNftAmountIsLow);
        }

        for _each in 1..split_count {
            new_metadata_array.push_back(new_metadata.clone());
        }
        let mut last_new_metadata: YLDMetadata = meta_original.clone();
        let multiplier: u128 = split_count_as_u128 - 1;
        last_new_metadata.asset_value =
            meta_original.asset_value - new_metadata.asset_value * multiplier;
        last_new_metadata.stable_value_gross =
            meta_original.stable_value_gross - new_metadata.stable_value_gross * multiplier;
        last_new_metadata.stable_value_net =
            meta_original.stable_value_net - new_metadata.stable_value_net * multiplier;
        last_new_metadata.deposit_fee_amount =
            meta_original.deposit_fee_amount - new_metadata.deposit_fee_amount * multiplier;
        last_new_metadata.haircut_amount =
            meta_original.haircut_amount - new_metadata.haircut_amount * multiplier;
        last_new_metadata.haircut_amount_asset_value = meta_original.haircut_amount_asset_value
            - new_metadata.haircut_amount_asset_value * multiplier;
        last_new_metadata.withdraw_fee_amount =
            meta_original.withdraw_fee_amount - new_metadata.withdraw_fee_amount * multiplier;
        last_new_metadata.insurance_fee_amount =
            meta_original.insurance_fee_amount - new_metadata.insurance_fee_amount * multiplier;

        if last_new_metadata.asset_value <= min_deposit_amount {
            panic_with_error!(env, CustomContractError::SplittedNftAmountIsLow);
        }
        new_metadata_array.push_back(last_new_metadata);

        if new_metadata_array.len() != split_count {
            panic_with_error!(env, CustomContractError::InvalidSplitLogic);
        }
        new_metadata_array
    }

    fn split_yld_nft_by_ratio(
        env: &Env,
        meta_original: &YLDMetadata,
        min_deposit_amount: u128,
        split_ratio: u32, // basis points (0–10000)
    ) -> Vec<YLDMetadata> {
        if split_ratio == 0 || split_ratio >= 10_000 {
            panic_with_error!(env, CustomContractError::InvalidSplitRatio);
        }

        let mut new_metadata_array: Vec<YLDMetadata> = Vec::new(env);

        let mut meta1 = meta_original.clone();
        let mut meta2 = meta_original.clone();

        let split_ratio_as_u128: u128 = u128::from(split_ratio);
        // --- Part 1 ---
        meta1.asset_value = meta1.asset_value * split_ratio_as_u128 / 10_000;
        meta1.stable_value_gross = meta1.stable_value_gross * split_ratio_as_u128 / 10_000;
        meta1.stable_value_net = meta1.stable_value_net * split_ratio_as_u128 / 10_000;
        meta1.deposit_fee_amount = meta1.deposit_fee_amount * split_ratio_as_u128 / 10_000;
        meta1.haircut_amount = meta1.haircut_amount * split_ratio_as_u128 / 10_000;
        meta1.haircut_amount_asset_value =
            meta1.haircut_amount_asset_value * split_ratio_as_u128 / 10_000;
        meta1.withdraw_fee_amount = meta1.withdraw_fee_amount * split_ratio_as_u128 / 10_000;
        meta1.insurance_fee_amount = meta1.insurance_fee_amount * split_ratio_as_u128 / 10_000;

        // --- Part 2 (Remaining) ---
        meta2.asset_value -= meta1.asset_value;
        meta2.stable_value_gross -= meta1.stable_value_gross;
        meta2.stable_value_net -= meta1.stable_value_net;
        meta2.deposit_fee_amount -= meta1.deposit_fee_amount;
        meta2.haircut_amount -= meta1.haircut_amount;
        meta2.haircut_amount_asset_value -= meta1.haircut_amount_asset_value;
        meta2.withdraw_fee_amount -= meta1.withdraw_fee_amount;
        meta2.insurance_fee_amount -= meta1.insurance_fee_amount;

        if meta1.asset_value <= min_deposit_amount {
            panic_with_error!(env, CustomContractError::SplittedNftAmountIsLow);
        }
        if meta2.asset_value <= min_deposit_amount {
            panic_with_error!(env, CustomContractError::SplittedNftAmountIsLow);
        }
        new_metadata_array.push_back(meta1);
        new_metadata_array.push_back(meta2);
        new_metadata_array
    }

    fn yld_split_internal(
        env: &Env,
        yld_address: &Address,
        yld_owner: &Address,
        old_token_id: u32,
        new_metadatas: Vec<YLDMetadata>,
    ) -> Vec<u32> {
        // burn YLD
        let yld_token_client = YldTokenClient::new(env, yld_address);
        let _: () =
            yld_token_client.burn(&env.current_contract_address(), &yld_owner, &old_token_id);

        // We assume YLD.mint returns u64 nft id
        let mut new_token_ids: Vec<u32> = Vec::new(&env);
        for each in new_metadatas {
            let token_id: u32 =
                yld_token_client.mint(&env.current_contract_address(), &yld_owner, &each);
            new_token_ids.push_back(token_id);
        }
        new_token_ids
    }
}

#[contractimpl]
impl YldSplitterTrait for YldSplitter {
    fn __constructor(env: Env, caller: Address, registry: Address) {
        caller.require_auth();
        AccessControl::init_access_control(&env, &caller);

        set_registry(&env, &registry);
    }

    /// Explicit upgrade, using registry’s AccessControl for UPGRADER_ROLE
    fn upgrade(env: Env, caller: Address, new_wasm_hash: BytesN<32>) {
        caller.require_auth();
        let registry = get_registry(&env);
        let registry_client = AccessControlClient::new(&env, &registry);

        let role = String::from_str(&env, UPGRADER_ROLE);
        if !registry_client.has_role(&caller, &role) {
            panic_with_error!(&env, CustomContractError::InvalidUpgrader);
        }

        env.deployer()
            .update_current_contract_wasm(new_wasm_hash.clone());

        env.events().publish_event(&ContractUpgradedEvent {
            new_impl: new_wasm_hash,
        });
    }

    fn split_yld(
        env: Env,
        caller: Address,
        asset_id: u64,
        id: u32,
        split_count: u32,
        split_ratio: u32,
        split_by_count: bool,
    ) {
        caller.require_auth();

        let registry = get_registry(&env);
        let asset = Self::assert_setup_done(&env, asset_id);
        let reg = StblRegisterClient::new(&env, &registry);
        let yld_token = reg.fetch_yld_token();
        let client = YldTokenClient::new(&env, &yld_token);

        let owner = client.owner_of(&id);
        if owner != caller {
            panic_with_error!(&env, CustomContractError::InvalidYldOwner);
        }

        let meta_original: YLDMetadata = client.get_nft_data(&id).unwrap();
        let new_metadata_array: Vec<YLDMetadata>;
        if split_by_count {
            new_metadata_array = Self::split_yld_nft_by_count(
                &env,
                &meta_original,
                asset.min_deposit_amount,
                split_count,
            );
        } else {
            new_metadata_array = Self::split_yld_nft_by_ratio(
                &env,
                &meta_original,
                asset.min_deposit_amount,
                split_ratio,
            );
        }

        let new_token_ids: Vec<u32> = YldSplitter::yld_split_internal(
            &env,
            &yld_token,
            &caller,
            id,
            new_metadata_array.clone(),
        );

        let mut token_ids: Vec<u32> = Vec::new(&env);
        let mut stakes: Vec<u128> = Vec::new(&env);
        let mut flags: Vec<bool> = Vec::new(&env);
        let asset_issuer_client = AssetIssuerClient::new(&env, &asset.issuer);
        let total_stake = meta_original.stable_value_net + meta_original.haircut_amount;
        token_ids.push_back(id);
        stakes.push_back(total_stake);
        flags.push_back(false);

        for index in 0..new_token_ids.len() {
            let token_id = new_token_ids.get(index).unwrap();
            let yld_metadata = new_metadata_array.get(index).unwrap();

            let total_stake = yld_metadata.stable_value_net + yld_metadata.haircut_amount;
            token_ids.push_back(token_id);
            stakes.push_back(total_stake);
            flags.push_back(true);
        }
        asset_issuer_client.modify_staking(
            &env.current_contract_address(),
            &token_ids,
            &stakes,
            &flags,
        );
    }

    // ---------- views ----------

    fn get_contract_version(env: Env) -> (String, u32) {
        (String::from_str(&env, CONTRACT_NAME), CONTRACT_VERSION)
    }

    fn fetch_registry(env: Env) -> Address {
        get_registry(&env)
    }
}

impl_access_control_for!(YldSplitter);

#[cfg(feature = "test-contract")]
mod test;
