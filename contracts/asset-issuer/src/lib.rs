#![no_std]
use pauser::Pauser;
use soroban_sdk::{contract, contractimpl, contracttype, Address, BytesN, Env, String};

use crate::events::{
    ContractUpgradedEvent, DepositAssetEvent, WithdrawAssetEvent, WithdrawAssetTreasuryEvent,
};
use access_control::AccessControl;
use stbl_core_interfaces::{
    core::StblCoreClient, oracle::AssetOracleClient, register::StblRegisterClient,
    vault::VaultClient, yield_distributor::YieldDistributorClient, yld_token::YldTokenClient,
};
use stbl_core_types::asset_definition::{
    AssetDefinition, YLDMetadata, FEES_CONSTANT, /*, StblError */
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

pub const DEFAULT_ADMIN_ROLE: &str = "DEFAULT_ADMIN_ROLE";
pub const UPGRADER_ROLE: &str = "UPGRADER_ROLE";

// ---------- small helpers for storage ----------

fn get_version(env: &Env) -> u64 {
    let key = DataKey::Version;
    env.storage().instance().get(&key).unwrap_or(0)
}

fn set_version(env: &Env, version: u64) {
    let key = DataKey::Version;
    env.storage().instance().set(&key, &version);
}

fn get_registry(env: &Env) -> Address {
    let key = DataKey::Registry;
    env.storage().instance().get(&key).unwrap()
}

fn set_registry(env: &Env, address: &Address) {
    let key = DataKey::Registry;
    env.storage().instance().set(&key, address);
}

fn get_asset_id(env: &Env) -> u64 {
    let key = DataKey::AssetId;
    env.storage().instance().get(&key).unwrap()
}

fn set_asset_id(env: &Env, asset_id: u64) {
    let key = DataKey::AssetId;
    env.storage().instance().set(&key, &asset_id);
}

// ----------------- main contract -----------------

#[contract]
pub struct StblAssetLT1;

#[contractimpl]
impl StblAssetLT1 {
    pub fn __constructor(env: Env, caller: Address, registry: Address, asset_id: u64) {
        caller.require_auth();
        AccessControl::init_access_control(&env, &caller);
        AccessControl::grant_role(
            &env,
            &caller,
            &caller,
            &String::from_str(&env, UPGRADER_ROLE),
        );

        set_version(&env, 1);
        set_registry(&env, &registry);
        set_asset_id(&env, asset_id);
    }

    /// Explicit upgrade, using registry’s AccessControl for UPGRADER_ROLE
    pub fn upgrade(env: Env, caller: Address, new_wasm_hash: BytesN<32>) {
        let registry = get_registry(&env);
        let reg = StblRegisterClient::new(&env, &registry);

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

    pub fn deposit(env: Env, caller: Address, asset_value: u128) -> u32 {
        Self::internal_deposit(&env, asset_value, caller.clone(), caller)
    }

    pub fn deposit_for(env: Env, caller: Address, asset_value: u128, yld_receiver: Address) -> u32 {
        Self::internal_deposit(&env, asset_value, caller, yld_receiver)
    }

    /// withdraw(tokenId) – user withdraw for themselves
    pub fn withdraw(env: Env, caller: Address, token_id: u32) {
        Self::internal_withdraw(&env, token_id, caller);
    }

    /// withdraw(tokenId, owner) – caller triggers withdraw for `_owner`
    pub fn withdraw_for(env: Env, caller: Address, token_id: u32, owner: Address) {
        // Caller can be some authorized actor; ownership is still checked within.
        let _ = caller;
        Self::internal_withdraw(&env, token_id, owner);
    }

    /// withdrawExpired(tokenId) – treasury-only
    pub fn withdraw_expired(env: Env, caller: Address, token_id: u32) {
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
    ) -> u32 {
        if asset_value == 0 {
            // STBL_Asset_InvalidDepositAmount(assetID, assetValue)
            panic!("STBL_Asset_InvalidDepositAmount");
        }

        let asset = Self::assert_setup_done(env);
        let registry = get_registry(env);
        let reg = StblRegisterClient::new(env, &registry);

        let yld_metadata = Self::generate_metadata(env, &asset, asset_value);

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

    fn internal_withdraw(env: &Env, token_id: u32, owner: Address) {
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

        // withdraw window: yieldDuration <= now <= duration
        // Solidity:
        // if (deposit + duration) < now) revert
        // if (deposit + yieldDuration) > now) revert
        if yld_metadata.deposit_timestamp + yld_metadata.fees.duration < now {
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

        env.events().publish_event(&WithdrawAssetEvent {
            owner,
            token_id,
            yld_metadata,
        });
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

    // ---------- Access Control ----------
    pub fn grant_role(env: Env, caller: Address, account: Address, role: String) -> bool {
        AccessControl::grant_role(&env, &caller, &account, &role);
        true
    }

    pub fn revoke_role(env: Env, caller: Address, account: Address, role: String) -> bool {
        AccessControl::revoke_role(&env, &caller, &account, &role);
        true
    }

    pub fn renounce_role(env: Env, caller: Address, account: Address, role: String) -> bool {
        AccessControl::renounce_role(&env, &caller, &account, &role);
        true
    }

    pub fn update_role_admin(
        env: Env,
        caller: Address,
        role: String,
        new_admin_role: String,
    ) -> bool {
        AccessControl::update_role_admin(&env, &caller, &role, &new_admin_role);
        true
    }

    pub fn has_role(env: Env, account: Address, role: String) -> bool {
        AccessControl::has_role(&env, &account, &role)
    }

    pub fn get_role_admin(env: Env, role: String) -> String {
        AccessControl::get_role_admin(&env, &role)
    }

    // ---------- Pauser ----------
    pub fn pause(env: Env, caller: Address) -> bool {
        Pauser::pause(&env, &caller);
        true
    }

    pub fn unpause(env: Env, caller: Address) -> bool {
        Pauser::unpause(&env, &caller);
        true
    }

    pub fn is_paused(env: Env) -> bool {
        Pauser::is_paused(&env)
    }
}

#[cfg(feature = "test-contract")]
mod test;
