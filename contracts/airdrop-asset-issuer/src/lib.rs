#![no_std]
use access_control::{impl_access_control_for, AccessControl};
use soroban_sdk::{
    contract, contractimpl, contracttype, panic_with_error, vec, Address, BytesN, Env, String, Vec,
};

use crate::{
    errors::CustomContractError,
    events::{
        ContractUpgradedEvent, DepositAssetEvent, DepositEvent, EmergencyFundsWithdrawEvent,
        FeesWithdrawnEvent, WithdrawAssetEvent, WithdrawAssetTreasuryEvent, WithdrawEvent,
        YieldDistributedEvent,
    },
};
use stbl_core_interfaces::{
    access_control::AccessControlClient, asset_issuer::AssetIssuerTrait, core::StblCoreClient,
    oracle::AssetOracleClient, register::StblRegisterClient, usst_token::UsstTokenClient,
    yield_distributor::YieldDistributorClient, yld_token::YldTokenClient,
};
use stbl_core_types::{
    asset_definition::{
        AssetDefinition, AssetType, ContractType, VaultStruct, YLDMetadata, FEES_CONSTANT,
    },
    decimal_converter::DecimalConverter,
    utils::touch_instance,
    EMERGENCY_ROLE, SPLITTER_ROLE, UPGRADER_ROLE, YD_ROLE,
};

pub(crate) mod errors;
pub mod events;
pub mod utils;

/// Internal storage keys
#[derive(Clone)]
#[contracttype]
pub enum DataKey {
    Version,
    Registry,
    AssetId,
    VaultData,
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

fn get_vault_data(env: &Env) -> VaultStruct {
    let key = DataKey::VaultData;
    match env.storage().instance().get(&key) {
        Some(value) => {
            touch_instance(env);
            return value;
        }
        None => VaultStruct {
            deposit_fees: 0,
            withdraw_fees: 0,
            insurance_fees: 0,
            yield_fees: 0,
            cumulative_hair_cut_value: 0,
            deposit_value_usd: 0,
            asset_deposit_gross: 0,
            asset_deposit_net: 0,
        },
    }
}

fn set_vault_data(env: &Env, data: &VaultStruct) {
    let key = DataKey::VaultData;
    env.storage().instance().set(&key, data);
    touch_instance(env);
}

// ----------------- main contract -----------------

#[contract]
pub struct AssetIssuer;

#[contractimpl]
impl AssetIssuer {
    pub fn __constructor(env: Env, caller: Address, registry: Address, asset_id: u64) {
        caller.require_auth();
        AccessControl::init_access_control(&env, &caller);

        set_version(&env, 1);
        set_registry(&env, &registry);
        set_asset_id(&env, asset_id);

        let asset: AssetDefinition = Self::fetch_asset_data(&env);
        if asset.contract_type != ContractType::DLT && asset.contract_type != ContractType::DPT {
            panic_with_error!(&env, CustomContractError::InvalidContractType);
        }
        if asset.asset_type != AssetType::ERC20 {
            panic_with_error!(&env, CustomContractError::InvalidAsset);
        }
    }

    /// Explicit upgrade, using registry’s AccessControl for UPGRADER_ROLE
    pub fn upgrade(env: Env, caller: Address, new_wasm_hash: BytesN<32>) {
        caller.require_auth();
        let registry = get_registry(&env);
        let reg = AccessControlClient::new(&env, &registry);

        let role = String::from_str(&env, UPGRADER_ROLE);
        if !reg.has_role(&caller, &role) {
            panic_with_error!(&env, CustomContractError::InvalidUpgrader);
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
    fn fetch_asset_data(env: &Env) -> AssetDefinition {
        let asset_id: u64 = get_asset_id(env);
        let registry: Address = get_registry(env);
        let stbl_register_client = StblRegisterClient::new(&env, &registry);
        let asset_data_raw: Option<AssetDefinition> =
            stbl_register_client.fetch_asset_data(&asset_id);

        if asset_data_raw.is_none() {
            panic_with_error!(&env, CustomContractError::AssetNotFound);
        }
        asset_data_raw.unwrap()
    }

    fn assert_setup_done(env: &Env) -> AssetDefinition {
        let asset_data: AssetDefinition = Self::fetch_asset_data(env);
        if !asset_data.is_active() {
            panic_with_error!(&env, CustomContractError::AssetNotActive);
        }
        asset_data
    }

    // internal functions
    fn calculate_price_differentiation_internal(env: &Env) -> u128 {
        let asset_data: AssetDefinition = Self::fetch_asset_data(env);
        let vault_data: VaultStruct = get_vault_data(env);
        let asset_oracle_client = AssetOracleClient::new(&env, &asset_data.oracle);

        let token = asset_data.token.clone();
        let token_client = UsstTokenClient::new(&env, &token);
        let token_decimals = token_client.decimals();

        let current_balance = token_client.balance(&env.current_contract_address());
        let accumulated_fees: u128 = vault_data.deposit_fees
            + vault_data.withdraw_fees
            + vault_data.insurance_fees
            + vault_data.yield_fees;
        let accumulated_fees_in_token_terms: u128 =
            DecimalConverter::convert_from_18_decimals(accumulated_fees, token_decimals);
        let balance_without_fees: u128 = current_balance as u128 - accumulated_fees_in_token_terms;

        let usd_value_of_deposited_amount = DecimalConverter::normalize_to_decimals_18(
            asset_oracle_client.fetch_forward_price(&balance_without_fees),
            token_decimals,
        );
        if usd_value_of_deposited_amount > vault_data.deposit_value_usd {
            return usd_value_of_deposited_amount - vault_data.deposit_value_usd;
        }
        0
    }

    fn deposit_erc20(env: &Env, asset: &AssetDefinition, from: &Address, metadata: &YLDMetadata) {
        // Transfer asset to vault (your token must support transfer())
        let token = asset.token.clone();
        let token_client = UsstTokenClient::new(&env, &token);

        let token_decimals = token_client.decimals();

        let token_amount =
            DecimalConverter::convert_from_18_decimals(metadata.asset_value, token_decimals);

        let balance_before = token_client.balance(&env.current_contract_address()) as u128;

        token_client.transfer_from(
            &env.current_contract_address(),
            &from,
            &env.current_contract_address(),
            &(DecimalConverter::convert_to_i128(&env, token_amount)),
        );

        let balance_after = token_client.balance(&env.current_contract_address()) as u128;
        let received = balance_after.saturating_sub(balance_before);
        if received != token_amount {
            panic_with_error!(&env, CustomContractError::IncorrectDepositAmount);
        }

        // Calculate fee asset values
        let oracle_client = AssetOracleClient::new(&env, &asset.oracle);

        let values: Vec<u128> = vec![
            &env,
            metadata.deposit_fee_amount,
            metadata.insurance_fee_amount,
        ];
        let inverse_prices = oracle_client.fetch_inverse_prices(&values);
        let deposit_fees_asset_value = inverse_prices.get(0).unwrap();
        let insurance_fee_asset_value = inverse_prices.get(1).unwrap();

        let mut vault = get_vault_data(&env);

        vault.asset_deposit_gross += metadata.asset_value;
        vault.asset_deposit_net +=
            metadata.asset_value - (deposit_fees_asset_value + insurance_fee_asset_value);

        vault.deposit_value_usd += metadata.stable_value_net + metadata.haircut_amount;

        vault.deposit_fees += deposit_fees_asset_value;
        vault.insurance_fees += insurance_fee_asset_value;
        vault.cumulative_hair_cut_value += metadata.haircut_amount;

        set_vault_data(&env, &vault);

        env.events().publish_event(&DepositEvent {
            token,
            from: from.clone(),
            deposit_value: metadata.asset_value,
            deposit_fee: metadata.deposit_fee_amount,
            insurance_fee: metadata.insurance_fee_amount,
            haircut: metadata.haircut_amount,
            deposit_fees_asset_value,
            insurance_fee_asset_value,
        });
    }

    //////////////////////////////////////////////////////
    //                  WITHDRAW
    //////////////////////////////////////////////////////

    fn withdraw_erc20(
        env: &Env,
        asset: &AssetDefinition,
        to: &Address,
        metadata: &YLDMetadata,
    ) -> u128 {
        let mut vault = get_vault_data(&env);
        let token = asset.token.clone();
        let token_client = UsstTokenClient::new(&env, &token);
        let token_decimals = token_client.decimals();

        let current_balance = token_client.balance(&env.current_contract_address());
        let oracle_client = AssetOracleClient::new(&env, &asset.oracle);

        // [H-01 Fix] Excluding accumulated fee reserves from the solvency check.
        //
        // Earlier, the full contract balance was being considered during the solvency
        // validation. Because of this, fee reserve tokens were also indirectly backing
        // user positions. In some edge cases, this could allow withdrawals even when
        // the actual user collateral (excluding fees) was insufficient.
        //
        // This may result in draining protocol fee reserves and can also create issues
        // with DLT confiscation handling.
        //
        // We are now applying the same fee-exclusion logic here which is already being
        // used inside `calculate_price_differentiation_internal`.
        //
        // In practice, we are carefully vetting and whitelisting only those assets
        // which are expected to maintain a non-decreasing price trend over time.
        // Still, having this additional validation makes the system safer and avoids
        // relying completely on external assumptions.
        let accumulated_fees =
            vault.deposit_fees + vault.withdraw_fees + vault.insurance_fees + vault.yield_fees;
        let accumulated_fees_in_token_terms =
            DecimalConverter::convert_from_18_decimals(accumulated_fees, token_decimals);
        let balance_without_fees =
            (current_balance as u128).saturating_sub(accumulated_fees_in_token_terms);

        let usd_value_of_deposit = oracle_client.fetch_forward_price(&balance_without_fees);
        let usd_value_of_deposit =
            DecimalConverter::normalize_to_decimals_18(usd_value_of_deposit, token_decimals);
        if usd_value_of_deposit < vault.deposit_value_usd {
            panic_with_error!(&env, CustomContractError::InsufficientVaultValue);
        }

        // calculate withdraw fee based on new Configuration
        let withdraw_fee_amount =
            (metadata.stable_value_gross * asset.withdraw_fees) / FEES_CONSTANT;
        let withdraw_asset_value = oracle_client.fetch_inverse_price(
            &(metadata.stable_value_net + metadata.haircut_amount - withdraw_fee_amount),
        );

        let withdraw_fee_asset_value = oracle_client.fetch_inverse_price(&withdraw_fee_amount);

        // Transfer out
        let token = asset.token.clone();
        let token_client = UsstTokenClient::new(&env, &token);

        let withdraw_amount =
            DecimalConverter::convert_from_18_decimals(withdraw_asset_value, token_decimals);
        token_client.transfer(
            &env.current_contract_address(),
            &to,
            &(DecimalConverter::convert_to_i128(&env, withdraw_amount)),
        );

        // Update vault
        vault.withdraw_fees += withdraw_fee_asset_value;
        vault.deposit_value_usd -= metadata.stable_value_net + metadata.haircut_amount;
        vault.cumulative_hair_cut_value -= metadata.haircut_amount;

        vault.asset_deposit_net -= withdraw_asset_value + withdraw_fee_asset_value;
        vault.asset_deposit_gross -= metadata.asset_value;

        set_vault_data(&env, &vault);

        env.events().publish_event(&WithdrawEvent {
            token,
            to: to.clone(),
            net_value: withdraw_asset_value,
            withdraw_fee: withdraw_fee_amount,
            withdraw_fee_asset_value,
            haircut: metadata.haircut_amount,
        });
        withdraw_amount
    }

    // ------------- internal deposit/withdraw logic -------------
    fn internal_deposit(
        env: &Env,
        asset_value: u128,
        sender: Address,
        yld_receiver: Address,
        min_usst_receive: Option<u128>,
    ) -> u32 {
        let asset = Self::assert_setup_done(env);
        let registry = get_registry(env);
        let reg = StblRegisterClient::new(env, &registry);

        let yld_metadata: YLDMetadata = Self::generate_metadata(env, &asset, asset_value);
        // TODO: Test case for Min Deposit value as direct and after Split
        if yld_metadata.asset_value <= asset.min_deposit_amount {
            panic_with_error!(&env, CustomContractError::MinDepositAmount);
        }
        if min_usst_receive.is_some() {
            if yld_metadata.stable_value_net < min_usst_receive.unwrap() {
                panic_with_error!(&env, CustomContractError::SlippageExceeded);
            }
        }

        // Vault deposit
        Self::deposit_erc20(&env, &asset, &sender, &yld_metadata);

        // Core.put (mints USST + YLD)
        let core_addr = reg.fetch_core();
        let core = StblCoreClient::new(env, &core_addr);
        let token_id = core.put(
            &env.current_contract_address(),
            &yld_receiver,
            &yld_metadata,
        );

        // enableStaking
        let dist = YieldDistributorClient::new(env, &asset.reward_distributor);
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
            panic_with_error!(&env, CustomContractError::AssetNotFound);
        }
        let yld_metadata: YLDMetadata = is_nft_exists.unwrap();

        // Valid asset ID check
        if yld_metadata.asset_id != get_asset_id(env) {
            panic_with_error!(&env, CustomContractError::InvalidAsset);
        }

        // Owner check
        let nft_owner = yld.owner_of(&token_id);
        if nft_owner != owner {
            panic_with_error!(&env, CustomContractError::UnauthorizedCaller);
        }

        // NFT not disabled
        if yld_metadata.is_disabled {
            panic_with_error!(&env, CustomContractError::YldDisabled);
        }

        let now = env.ledger().timestamp();

        if yld_metadata.deposit_timestamp + yld_metadata.fees.yield_duration > now {
            panic_with_error!(&env, CustomContractError::YieldDurationNotReached);
        }
        if asset.contract_type == ContractType::DLT
            && yld_metadata.deposit_timestamp + yld_metadata.fees.duration < now
        {
            panic_with_error!(&env, CustomContractError::WithdrawalDurationExceeded);
        }

        // Claim rewards
        let dist = YieldDistributorClient::new(env, &asset.reward_distributor);

        // Vault withdraw to owner
        let asset_out_value = Self::withdraw_erc20(&env, &asset, &owner, &yld_metadata);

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
        asset_out_value
    }

    // ------------- metadata generation -------------

    fn generate_metadata(env: &Env, asset: &AssetDefinition, asset_value: u128) -> YLDMetadata {
        let asset_id = get_asset_id(env);

        let mut meta = YLDMetadata::default(env);
        meta.asset_id = asset_id;
        meta.is_disabled = false;
        meta.deposit_timestamp = env.ledger().timestamp();

        let token_client = UsstTokenClient::new(env, &asset.token);
        let token_decimals = token_client.decimals();
        meta.asset_value = DecimalConverter::normalize_to_decimals_18(asset_value, token_decimals);

        // Snapshot fee struct from asset
        meta.fees.deposit_fee = asset.deposit_fees;
        meta.fees.withdraw_fee = asset.withdraw_fees;
        meta.fees.hair_cut = asset.cut;
        meta.fees.insurance_fee = asset.insurance_fees;
        meta.fees.duration = asset.duration;
        meta.fees.yield_duration = asset.yield_duration;

        // Oracle pricing
        let oracle = AssetOracleClient::new(env, &asset.oracle);

        // USD gross value
        meta.stable_value_gross = oracle.fetch_forward_price(&meta.asset_value);

        // Fee calculations (like STBL_MetadataLib.calculateDepositFees)
        // All fee percentages are in FEES_CONSTANT (e.g., 1e9).
        meta.deposit_fee_amount = (meta.stable_value_gross * meta.fees.deposit_fee) / FEES_CONSTANT;
        meta.haircut_amount = (meta.stable_value_gross * meta.fees.hair_cut) / FEES_CONSTANT;
        meta.insurance_fee_amount =
            (meta.stable_value_gross * meta.fees.insurance_fee) / FEES_CONSTANT;
        meta.withdraw_fee_amount =
            (meta.stable_value_gross * meta.fees.withdraw_fee) / FEES_CONSTANT;

        // Haircut in asset terms
        meta.haircut_amount_asset_value = oracle.fetch_inverse_price(&meta.haircut_amount);

        // Net stable value (USST minted)
        meta.stable_value_net = meta.stable_value_gross
            - (meta.deposit_fee_amount + meta.haircut_amount + meta.insurance_fee_amount);

        meta
    }
}

#[contractimpl]
impl AssetIssuerTrait for AssetIssuer {
    fn modify_staking(
        env: Env,
        caller: Address,
        token_ids: Vec<u32>,
        stakes: Vec<u128>,
        flags: Vec<bool>,
    ) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, SPLITTER_ROLE));

        let asset: AssetDefinition = Self::fetch_asset_data(&env);
        let dist = YieldDistributorClient::new(&env, &asset.reward_distributor);

        assert_eq!(token_ids.len() == stakes.len(), true);
        assert_eq!(token_ids.len() == flags.len(), true);

        // Value conservation: total stake being disabled (burned positions)
        // must equal total stake being enabled (new positions). Prevents the splitter
        // role from forging or destroying staking value during a split/merge.
        let mut disabled_total: u128 = 0;
        let mut enabled_total: u128 = 0;
        for index in 0..token_ids.len() {
            let flag: bool = flags.get(index).unwrap();
            let stake: u128 = stakes.get(index).unwrap();
            if flag {
                enabled_total += stake;
            } else {
                disabled_total += stake;
            }
        }
        if disabled_total != enabled_total {
            panic_with_error!(&env, CustomContractError::StakingValueMismatch);
        }

        for index in 0..token_ids.len() {
            let token_id: u32 = token_ids.get(index).unwrap();
            let flag: bool = flags.get(index).unwrap();

            let total_stake = stakes.get(index).unwrap();
            if flag {
                dist.enable_staking(
                    &env.current_contract_address(),
                    &(token_id as u64),
                    &total_stake,
                );
            } else {
                dist.disable_staking(
                    &env.current_contract_address(),
                    &(token_id as u64),
                    &total_stake,
                );
            }
        }
    }

    //////////////////////////////////////////////////////
    //              YIELD DISTRIBUTION
    //////////////////////////////////////////////////////

    fn distribute_yield(env: Env, caller: Address) {
        caller.require_auth();

        let asset: AssetDefinition = Self::fetch_asset_data(&env);

        AccessControl::require_role(&env, &caller, &String::from_str(&env, YD_ROLE));

        let mut vault = get_vault_data(&env);

        let oracle_client = AssetOracleClient::new(&env, &asset.oracle);

        let diff = Self::calculate_price_differentiation_internal(&env);

        if diff == 0 {
            return; // no yield
        }

        let (yield_usd, yield_fee_usd) = asset.calculate_yield_fee(diff);

        let yield_fee_asset = oracle_client.fetch_inverse_price(&yield_fee_usd);
        let yield_asset = oracle_client.fetch_inverse_price(&yield_usd);

        vault.yield_fees += yield_fee_asset;
        // Note: We are not updating asset_deposit_net since yield is airdrop token, not price increment
        // vault.asset_deposit_net -= yield_asset + yield_fee_asset;

        let distributor = asset.reward_distributor;
        let distributor_client = YieldDistributorClient::new(&env, &distributor);

        let token_client = UsstTokenClient::new(&env, &asset.token);
        let token_decimals = token_client.decimals();

        let decimal_adjusted_yield_asset_value =
            DecimalConverter::convert_from_18_decimals(yield_asset, token_decimals);
        let _: () = token_client.approve(
            &env.current_contract_address(), // token owner
            &distributor,                    // token spender
            &(DecimalConverter::convert_to_i128(&env, decimal_adjusted_yield_asset_value)), // fund amount
            &(env.ledger().max_live_until_ledger()),
        );

        distributor_client.distribute_reward(
            &env.current_contract_address(),
            &decimal_adjusted_yield_asset_value,
        );

        set_vault_data(&env, &vault);

        env.events().publish_event(&YieldDistributedEvent {
            token: asset.token,
            distributor,
            net_yield: yield_usd,
            yield_fee: yield_fee_usd,
            yield_value: yield_asset,
        });
    }

    //////////////////////////////////////////////////////
    //                FEE WITHDRAW
    //////////////////////////////////////////////////////

    fn withdraw_fees(env: Env, caller: Address) {
        caller.require_auth();

        let registry = get_registry(&env);
        let reg_client = StblRegisterClient::new(&env, &registry);

        let treasury = reg_client.fetch_treasury();
        if treasury != caller {
            panic_with_error!(&env, CustomContractError::InvalidTreasury);
        }

        let asset_id = get_asset_id(&env);
        let asset: AssetDefinition = reg_client.fetch_asset_data(&asset_id).unwrap();

        let mut vault: VaultStruct = get_vault_data(&env);

        let total_fees =
            vault.deposit_fees + vault.withdraw_fees + vault.yield_fees + vault.insurance_fees;
        if total_fees == 0 {
            panic_with_error!(&env, CustomContractError::ZeroWithdrawalFees);
        }

        let token_client = UsstTokenClient::new(&env, &asset.token);
        let token_decimals = token_client.decimals();

        let decimal_adjusted_total_fees =
            DecimalConverter::convert_from_18_decimals(total_fees, token_decimals);

        env.events().publish_event(&FeesWithdrawnEvent {
            treasury: treasury.clone(),
            deposit_fees: vault.deposit_fees,
            withdraw_fees: vault.withdraw_fees,
            yield_fees: vault.yield_fees,
            insurance_fees: vault.insurance_fees,
            total_fees_asset_value: total_fees,
        });

        // Reset
        vault.deposit_fees = 0;
        vault.withdraw_fees = 0;
        vault.yield_fees = 0;
        vault.insurance_fees = 0;
        set_vault_data(&env, &vault);
        token_client.transfer(
            &env.current_contract_address(),
            &treasury,
            &(DecimalConverter::convert_to_i128(&env, decimal_adjusted_total_fees)),
        );
    }

    //////////////////////////////////////////////////////
    //            EMERGENCY WITHDRAW
    //////////////////////////////////////////////////////

    fn emergency_withdraw(env: Env, caller: Address) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, EMERGENCY_ROLE));

        let registry = get_registry(&env);
        let reg_client = StblRegisterClient::new(&env, &registry);

        let treasury = reg_client.fetch_treasury();

        let asset_id = get_asset_id(&env);
        let asset: AssetDefinition = reg_client.fetch_asset_data(&asset_id).unwrap();

        if !asset.is_in_emergency_stop() {
            panic_with_error!(&env, CustomContractError::AssetIsNotInEmergencyStop);
        }

        let vault: VaultStruct = get_vault_data(&env);

        let total_fees =
            vault.deposit_fees + vault.withdraw_fees + vault.yield_fees + vault.insurance_fees;
        if total_fees != 0 {
            panic_with_error!(&env, CustomContractError::UncollectedFeesExist);
        }

        let token_client = UsstTokenClient::new(&env, &asset.token);

        let balance = token_client.balance(&env.current_contract_address());

        token_client.transfer(&env.current_contract_address(), &treasury, &balance);

        env.events().publish_event(&EmergencyFundsWithdrawEvent {
            amount: balance as u128,
        });
    }

    // ---------- views ----------
    fn fetch_vault_data(env: Env) -> VaultStruct {
        get_vault_data(&env)
    }

    fn calculate_price_differentiation(env: Env) -> u128 {
        Self::calculate_price_differentiation_internal(&env)
    }

    fn version(env: Env) -> u64 {
        get_version(&env)
    }

    fn fetch_asset_id(env: Env) -> u64 {
        get_asset_id(&env)
    }

    fn fetch_registry(env: Env) -> Address {
        get_registry(&env)
    }

    // ---------- deposit ----------

    fn deposit(
        env: Env,
        caller: Address,
        asset_value: u128,
        min_usst_receive: Option<u128>,
    ) -> u32 {
        caller.require_auth();
        Self::internal_deposit(&env, asset_value, caller.clone(), caller, min_usst_receive)
    }

    fn deposit_for(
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
    fn withdraw(env: Env, caller: Address, token_id: u32, min_asset_receive: Option<u128>) {
        caller.require_auth();
        let asset_out_value = Self::internal_withdraw(&env, token_id, caller);
        if min_asset_receive.is_some() {
            if asset_out_value < min_asset_receive.unwrap() {
                panic_with_error!(&env, CustomContractError::SlippageExceeded);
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
    fn withdraw_expired(env: Env, caller: Address, token_id: u32) {
        caller.require_auth();
        let asset = Self::assert_setup_done(&env);
        let registry = get_registry(&env);
        let reg = StblRegisterClient::new(&env, &registry);

        let treasury = reg.fetch_treasury();
        if caller != treasury {
            panic_with_error!(&env, CustomContractError::InvalidTreasury);
        }
        if asset.contract_type != ContractType::DLT {
            panic_with_error!(&env, CustomContractError::WithdrawExpiredNotAllowed);
        }

        let yld_addr = reg.fetch_yld_token();
        let yld = YldTokenClient::new(&env, &yld_addr);

        let is_nft_exists = yld.get_nft_data(&token_id);
        if is_nft_exists.is_none() {
            panic_with_error!(&env, CustomContractError::AssetNotFound);
        }
        let yld_metadata: YLDMetadata = is_nft_exists.unwrap();
        if yld_metadata.asset_id != get_asset_id(&env) {
            // STBL_Asset_InvalidAsset
            panic_with_error!(&env, CustomContractError::InvalidAsset);
        }

        let now = env.ledger().timestamp();

        // ensures protocol can only withdraw AFTER duration has passed
        // Solidity: if (depositTimestamp + duration) >= now) revert
        if yld_metadata.deposit_timestamp + yld_metadata.fees.duration >= now {
            panic_with_error!(&env, CustomContractError::WithdrawalDurationNotReached);
        }

        let dist = YieldDistributorClient::new(&env, &asset.reward_distributor);

        // claim yield first
        dist.claim(&env.current_contract_address(), &(token_id as u64));

        // Vault withdraw to treasury
        Self::withdraw_erc20(&env, &asset, &treasury, &yld_metadata);

        // Disable staking
        let total_stake = yld_metadata.stable_value_net + yld_metadata.haircut_amount;
        dist.disable_staking(
            &env.current_contract_address(),
            &(token_id as u64),
            &total_stake,
        );

        yld.disable_nft(&env.current_contract_address(), &token_id);

        env.events().publish_event(&WithdrawAssetTreasuryEvent {
            treasury,
            token_id,
            yld_metadata,
        });
    }
}

impl_access_control_for!(AssetIssuer);

#[cfg(feature = "test-contract")]
mod test;
