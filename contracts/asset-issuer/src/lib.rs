#![no_std]
use soroban_sdk::{contract, contractimpl, contracttype, Address, BytesN, Env, String};

use crate::events::{
    ContractUpgradedEvent, DepositAssetEvent, WithdrawAssetEvent, WithdrawAssetTreasuryEvent,
};
use stbl_core_interfaces::{
    access_control::AccessControlClient, core::StblCoreClient, oracle::AssetOracleClient,
    register::StblRegisterClient, vault::VaultClient, yield_distributor::YieldDistributorClient,
    yld_token::YldTokenClient,
};
use stbl_core_types::{
    asset_definition::{AssetDefinition, ContractType, YLDMetadata, FEES_CONSTANT},
    utils::touch_instance,
    UPGRADER_ROLE,
};

pub mod events;
pub mod utils;

/// Internal storage keys
#[derive(Clone)]
#[contracttype]
pub enum DataKey {
    Version,
    Registry,
    AssetId,
}

// ---------- small helpers for storage ----------

fn get_version(env: &Env) -> u64 {
    let key = DataKey::Version;
    touch_instance(env);
    env.storage().instance().get(&key).unwrap_or(0)
}

fn set_version(env: &Env, version: u64) {
    let key = DataKey::Version;
    env.storage().instance().set(&key, &version);
    touch_instance(env);
}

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

fn get_asset_id(env: &Env) -> u64 {
    let key = DataKey::AssetId;
    touch_instance(env);
    env.storage().instance().get(&key).unwrap()
}

fn set_asset_id(env: &Env, asset_id: u64) {
    let key = DataKey::AssetId;
    env.storage().instance().set(&key, &asset_id);
    touch_instance(env);
}

// ----------------- main contract -----------------

#[contract]
pub struct AssetIssuer;

#[contractimpl]
impl AssetIssuer {
    pub fn __constructor(env: Env, caller: Address, registry: Address, asset_id: u64) {
        caller.require_auth();

        set_version(&env, 1);
        set_registry(&env, &registry);
        set_asset_id(&env, asset_id);
    }

    /// Explicit upgrade, using registry’s AccessControl for UPGRADER_ROLE
    pub fn upgrade(env: Env, caller: Address, new_wasm_hash: BytesN<32>) {
        caller.require_auth();
        let registry = get_registry(&env);
        let reg = AccessControlClient::new(&env, &registry);

        let role = String::from_str(&env, UPGRADER_ROLE);
        if !reg.has_role(&caller, &role) {
            panic!("STBL_UnauthorizedCaller");
        }

        let ver = get_version(&env);
        set_version(&env, ver + 1);

        env.deployer()
            .update_current_contract_wasm(new_wasm_hash.clone());

        env.events().publish_event(&ContractUpgradedEvent {
            new_impl: new_wasm_hash,
        });
    }

    // ---------- is_setup_done modifier ----------
    fn assert_setup_done(env: &Env) -> AssetDefinition {
        let asset_id: u64 = get_asset_id(env);
        let registry: Address = get_registry(env);
        let stbl_register_client = StblRegisterClient::new(&env, &registry);
        let asset_data_raw: Option<AssetDefinition> =
            stbl_register_client.fetch_asset_data(&asset_id);

        if asset_data_raw.is_none() {
            panic!("STBL_AssetNotFound");
        }
        let asset_data: AssetDefinition = asset_data_raw.unwrap();
        if !asset_data.is_active() {
            panic!("STBL_Asset_NotInitialized");
        }
        asset_data
    }

    // ---------- views ----------
    pub fn version(env: Env) -> u64 {
        get_version(&env)
    }

    pub fn fetch_asset_id(env: Env) -> u64 {
        get_asset_id(&env)
    }

    pub fn fetch_registry(env: Env) -> Address {
        get_registry(&env)
    }

    // ---------- deposit ----------

    pub fn deposit(
        env: Env,
        caller: Address,
        asset_value: u128,
        min_usst_receive: Option<u128>,
    ) -> u32 {
        caller.require_auth();
        Self::internal_deposit(&env, asset_value, caller.clone(), caller, min_usst_receive)
    }

    pub fn deposit_for(
        env: Env,
        caller: Address,
        asset_value: u128,
        yld_receiver: Address,
        min_usst_receive: Option<u128>,
    ) -> u32 {
        caller.require_auth();
        Self::internal_deposit(&env, asset_value, caller, yld_receiver, min_usst_receive)
    }

    /// withdraw(tokenId) – user withdraw for themselves
    pub fn withdraw(env: Env, caller: Address, token_id: u32, min_asset_receive: Option<u128>) {
        caller.require_auth();
        let asset_out_value = Self::internal_withdraw(&env, token_id, caller);
        if min_asset_receive.is_some() {
            if asset_out_value < min_asset_receive.unwrap() {
                panic!("STBL_SlippageExceeded");
            }
        }
    }

    /// withdraw(tokenId, owner) – caller triggers withdraw for `_owner`
    // pub fn withdraw_for(env: Env, caller: Address, token_id: u32, owner: Address) {
    //     // Caller can be some authorized actor; ownership is still checked within.
    //     let _ = caller;
    //     Self::internal_withdraw(&env, token_id, owner);
    // }

    /// withdrawExpired(tokenId) – treasury-only
    pub fn withdraw_expired(env: Env, caller: Address, token_id: u32) {
        caller.require_auth();
        let asset = Self::assert_setup_done(&env);
        let registry = get_registry(&env);
        let reg = StblRegisterClient::new(&env, &registry);

        let treasury = reg.fetch_treasury();
        if caller != treasury {
            panic!("STBL_InvalidTreasury");
        }

        let yld_addr = reg.fetch_yld_token();
        let yld = YldTokenClient::new(&env, &yld_addr);

        let is_nft_exists = yld.get_nft_data(&token_id);
        if is_nft_exists.is_none() {
            panic!("STBL_Asset_NotFound");
        }
        let yld_metadata: YLDMetadata = is_nft_exists.unwrap();
        if yld_metadata.asset_id != get_asset_id(&env) {
            // STBL_Asset_InvalidAsset
            panic!("STBL_Asset_InvalidAsset");
        }

        let now = env.ledger().timestamp();

        // ensures protocol can only withdraw AFTER duration has passed
        // Solidity: if (depositTimestamp + duration) >= now) revert
        if yld_metadata.deposit_timestamp + yld_metadata.fees.duration >= now {
            panic!("STBL_Asset_WithdrawDurationNotReached");
        }

        // If NFT is disabled, claim yield first
        if yld_metadata.is_disabled {
            let dist_addr = asset
                .reward_distributor
                .clone()
                .expect("reward_distributor not set");
            let dist = YieldDistributorClient::new(&env, &dist_addr);
            dist.claim(&env.current_contract_address(), &(token_id as u64));
        }

        // Vault withdraw to treasury
        let vault_addr = asset.vault.clone().expect("vault not set");
        let vault = VaultClient::new(&env, &vault_addr);
        vault.withdraw_erc20(&env.current_contract_address(), &treasury, &yld_metadata);

        // Disable staking
        let dist_addr = asset
            .reward_distributor
            .clone()
            .expect("reward_distributor not set");
        let dist = YieldDistributorClient::new(&env, &dist_addr);
        let total_stake = yld_metadata.stable_value_net + yld_metadata.haircut_amount;
        dist.disable_staking(
            &env.current_contract_address(),
            &(token_id as u64),
            &total_stake,
        );

        env.events().publish_event(&WithdrawAssetTreasuryEvent {
            treasury,
            token_id,
            yld_metadata,
        });
    }

    // ------------- internal deposit/withdraw logic -------------
    fn internal_deposit(
        env: &Env,
        asset_value: u128,
        sender: Address,
        yld_receiver: Address,
        min_usst_receive: Option<u128>,
    ) -> u32 {
        if asset_value == 0 {
            // STBL_Asset_InvalidDepositAmount(assetID, assetValue)
            panic!("STBL_Asset_InvalidDepositAmount");
        }

        let asset = Self::assert_setup_done(env);
        let registry = get_registry(env);
        let reg = StblRegisterClient::new(env, &registry);

        let yld_metadata = Self::generate_metadata(env, &asset, asset_value);
        if min_usst_receive.is_some() {
            if yld_metadata.stable_value_net < min_usst_receive.unwrap() {
                panic!("STBL_SlippageExceeded");
            }
        }

        // Vault deposit
        let vault_addr = asset.vault.clone().expect("vault not set");
        let vault = VaultClient::new(env, &vault_addr);
        vault.deposit_erc20(&env.current_contract_address(), &sender, &yld_metadata);

        // Core.put (mints USST + YLD)
        let core_addr = reg.fetch_core();
        let core = StblCoreClient::new(env, &core_addr);
        let token_id = core.put(
            &env.current_contract_address(),
            &yld_receiver,
            &yld_metadata,
        );

        // enableStaking
        let dist_addr = asset
            .reward_distributor
            .clone()
            .expect("reward_distributor not set");
        let dist = YieldDistributorClient::new(env, &dist_addr);
        let total_stake = yld_metadata.stable_value_net + yld_metadata.haircut_amount;
        dist.enable_staking(
            &env.current_contract_address(),
            &(token_id as u64),
            &total_stake,
        );

        env.events().publish_event(&DepositAssetEvent {
            yld_receiver,
            token_id,
            yld_metadata,
        });

        token_id
    }

    fn internal_withdraw(env: &Env, token_id: u32, owner: Address) -> u128 {
        let asset = Self::assert_setup_done(env);
        let registry = get_registry(env);
        let reg = StblRegisterClient::new(env, &registry);

        let yld_addr = reg.fetch_yld_token();
        let yld = YldTokenClient::new(env, &yld_addr);

        let is_nft_exists = yld.get_nft_data(&token_id);
        if is_nft_exists.is_none() {
            panic!("STBL_Asset_NotFound");
        }
        let yld_metadata: YLDMetadata = is_nft_exists.unwrap();

        // Valid asset ID check
        if yld_metadata.asset_id != get_asset_id(env) {
            panic!("STBL_Asset_InvalidAsset");
        }

        // Owner check
        let nft_owner = yld.owner_of(&token_id);
        if nft_owner != owner {
            panic!("STBL_Asset_InvalidAsset");
        }

        // NFT not disabled
        if yld_metadata.is_disabled {
            panic!("STBL_YLDDisabled");
        }

        let now = env.ledger().timestamp();

        if asset.contract_type == ContractType::LT
            && yld_metadata.deposit_timestamp + yld_metadata.fees.duration > now
        {
            panic!("STBL_Asset_WithdrawDurationNotReached");
        }
        if yld_metadata.deposit_timestamp + yld_metadata.fees.yield_duration > now {
            panic!("STBL_Asset_YieldDurationNotReached");
        }

        // Claim rewards
        let dist_addr = asset
            .reward_distributor
            .clone()
            .expect("reward_distributor not set");
        let dist = YieldDistributorClient::new(env, &dist_addr);
        dist.claim(&env.current_contract_address(), &(token_id as u64));

        // Vault withdraw to owner
        let vault_addr = asset.vault.clone().expect("vault not set");
        let vault = VaultClient::new(env, &vault_addr);
        vault.withdraw_erc20(&env.current_contract_address(), &owner, &yld_metadata);

        // Disable staking
        let total_stake = yld_metadata.stable_value_net + yld_metadata.haircut_amount;
        dist.disable_staking(
            &env.current_contract_address(),
            &(token_id as u64),
            &total_stake,
        );

        // Core.exit
        let core_addr = reg.fetch_core();
        let core = StblCoreClient::new(env, &core_addr);
        core.exit(
            &env.current_contract_address(),
            &get_asset_id(env),
            &owner.clone(),
            &token_id,
            &yld_metadata.stable_value_net,
        );

        let asset_out_value: u128 = yld_metadata.stable_value_net;
        env.events().publish_event(&WithdrawAssetEvent {
            owner,
            token_id,
            yld_metadata,
        });
        asset_out_value
    }

    // ------------- metadata generation -------------

    fn generate_metadata(env: &Env, asset: &AssetDefinition, asset_value: u128) -> YLDMetadata {
        let asset_id = get_asset_id(env);

        let mut meta = YLDMetadata::default(env);
        meta.asset_id = asset_id;
        meta.is_disabled = false;
        meta.deposit_timestamp = env.ledger().timestamp();

        // 🔢 Normalize asset value to 18 decimals
        // You already ported DecimalConverter; use that here.
        // Pseudo-call, adjust to your actual API:
        //
        // let token_decimals = your_decimal_helper_to_get_decimals(asset.token.unwrap());
        // meta.asset_value = DecimalConverter::normalize_to_decimals_18(asset_value, token_decimals);
        //
        // For now, if you want to keep it simple, you can just:
        meta.asset_value = asset_value;

        // Snapshot fee struct from asset
        meta.fees.deposit_fee = asset.deposit_fees;
        meta.fees.withdraw_fee = asset.withdraw_fees;
        meta.fees.hair_cut = asset.cut;
        meta.fees.insurance_fee = asset.insurance_fees;
        meta.fees.duration = asset.duration;
        meta.fees.yield_duration = asset.yield_duration;

        // Oracle pricing
        let oracle_addr = asset.oracle.clone().expect("oracle not set");
        let oracle = AssetOracleClient::new(env, &oracle_addr);

        // USD gross value
        meta.stable_value_gross = oracle.fetch_forward_price(&meta.asset_value);

        // Fee calculations (like STBL_MetadataLib.calculateDepositFees)
        // All fee percentages are in FEES_CONSTANT (e.g., 1e9).
        meta.deposit_fee_amount =
            (meta.stable_value_gross * meta.fees.deposit_fee as u128) / FEES_CONSTANT as u128;
        meta.haircut_amount =
            (meta.stable_value_gross * meta.fees.hair_cut as u128) / FEES_CONSTANT as u128;
        meta.insurance_fee_amount =
            (meta.stable_value_gross * meta.fees.insurance_fee as u128) / FEES_CONSTANT as u128;
        meta.withdraw_fee_amount =
            (meta.stable_value_gross * meta.fees.withdraw_fee as u128) / FEES_CONSTANT as u128;

        // Haircut in asset terms
        meta.haircut_amount_asset_value = oracle.fetch_inverse_price(&meta.haircut_amount);

        // Net stable value (USST minted)
        meta.stable_value_net = meta.stable_value_gross
            - (meta.deposit_fee_amount + meta.haircut_amount + meta.insurance_fee_amount);

        meta
    }
}

#[cfg(feature = "test-contract")]
mod test;
