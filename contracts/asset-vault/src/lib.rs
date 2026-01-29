#![no_std]
use soroban_sdk::{contract, contractimpl, contracttype, Address, BytesN, Env, String};

use crate::events::{
    ContractUpgradedEvent, DepositEvent, EmergencyFundsWithdrawEvent, FeesWithdrawnEvent,
    WithdrawEvent, YieldDistributedEvent,
};
use access_control::{impl_access_control_for, AccessControl};
use stbl_core_interfaces::{
    access_control::AccessControlClient, oracle::AssetOracleClient, register::StblRegisterClient,
    usst_token::UsstTokenClient, vault::VaultTrait, yield_distributor::YieldDistributorClient,
};
use stbl_core_types::{
    asset_definition::{AssetDefinition, ContractType, VaultStruct, YLDMetadata, FEES_CONSTANT},
    decimal_converter::DecimalConverter,
    utils::touch_instance,
    EMERGENCY_ROLE, UPGRADER_ROLE,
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
pub struct AssetVault;

#[contractimpl]
impl AssetVault {
    pub fn __constructor(env: Env, caller: Address, registry: Address, asset_id: u64) {
        caller.require_auth();
        AccessControl::init_access_control(&env, &caller);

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

    fn fetch_asset_data(env: &Env) -> AssetDefinition {
        let asset_id: u64 = get_asset_id(env);
        let registry: Address = get_registry(env);
        let stbl_register_client = StblRegisterClient::new(&env, &registry);
        let asset_data_raw: Option<AssetDefinition> =
            stbl_register_client.fetch_asset_data(&asset_id);

        if asset_data_raw.is_none() {
            panic!("STBL_AssetNotFound");
        }
        asset_data_raw.unwrap()
    }

    // ---------- is_valid_issuer modifier ----------
    fn assert_issuer(env: &Env, caller: &Address) -> AssetDefinition {
        let asset_data: AssetDefinition = Self::fetch_asset_data(env);
        if !asset_data.is_issuer(caller) {
            panic!("STBL_Asset_InvalidIssuer");
        }
        asset_data
    }

    fn calculate_price_differentiation_internal(env: &Env) -> u128 {
        let asset_data: AssetDefinition = Self::fetch_asset_data(env);
        let vault_data: VaultStruct = get_vault_data(env);
        let asset_oracle_client = AssetOracleClient::new(&env, &asset_data.oracle.unwrap());
        let usd_value_of_deposited_amount =
            asset_oracle_client.fetch_forward_price(&vault_data.asset_deposit_net);
        if usd_value_of_deposited_amount > vault_data.deposit_value_usd {
            return usd_value_of_deposited_amount - vault_data.deposit_value_usd;
        }
        0
    }
}

impl_access_control_for!(AssetVault);

#[contractimpl]
impl VaultTrait for AssetVault {
    fn deposit_erc20(env: Env, caller: Address, from: Address, metadata: YLDMetadata) {
        caller.require_auth();

        let asset: AssetDefinition = Self::assert_issuer(&env, &caller);

        // Transfer asset to vault (your token must support transfer())
        let token = asset.token.unwrap();
        let token_client = UsstTokenClient::new(&env, &token);

        let token_decimals = token_client.decimals();

        let token_amount =
            DecimalConverter::convert_from_18_decimals(metadata.asset_value, token_decimals);
        token_client.transfer_from(
            &env.current_contract_address(),
            &from,
            &env.current_contract_address(),
            &(token_amount as i128),
        );

        // Calculate fee asset values
        let oracle = asset.oracle.unwrap();
        let oracle_client = AssetOracleClient::new(&env, &oracle);

        let deposit_fees_asset_value =
            oracle_client.fetch_inverse_price(&metadata.deposit_fee_amount);
        let insurance_fee_asset_value =
            oracle_client.fetch_inverse_price(&metadata.insurance_fee_amount);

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
            from,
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

    fn withdraw_erc20(env: Env, caller: Address, to: Address, metadata: YLDMetadata) -> u128 {
        caller.require_auth();

        let asset: AssetDefinition = Self::assert_issuer(&env, &caller);

        let mut vault = get_vault_data(&env);

        let oracle = asset.oracle.unwrap();
        let oracle_client = AssetOracleClient::new(&env, &oracle);

        let usd_value_of_deposit = oracle_client.fetch_forward_price(&vault.asset_deposit_net);

        if usd_value_of_deposit < vault.deposit_value_usd {
            panic!("STBL_Asset_InsufficientVaultValue");
        }

        // calculate withdraw fee based on new Configuration
        let withdraw_fee_amount =
            (metadata.stable_value_gross * asset.withdraw_fees) / FEES_CONSTANT;
        let withdraw_asset_value = oracle_client.fetch_inverse_price(
            &(metadata.stable_value_net + metadata.haircut_amount - withdraw_fee_amount),
        );

        let withdraw_fee_asset_value = oracle_client.fetch_inverse_price(&withdraw_fee_amount);

        // Transfer out
        let token = asset.token.unwrap();
        let token_client = UsstTokenClient::new(&env, &token);
        let token_decimals = token_client.decimals();

        let withdraw_amount =
            DecimalConverter::convert_from_18_decimals(withdraw_asset_value, token_decimals);
        token_client.transfer(
            &env.current_contract_address(),
            &to,
            &(withdraw_amount as i128),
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
            to,
            net_value: withdraw_asset_value,
            withdraw_fee: withdraw_fee_amount,
            withdraw_fee_asset_value,
            haircut: metadata.haircut_amount,
        });
        withdraw_amount
    }

    //////////////////////////////////////////////////////
    //              YIELD DISTRIBUTION
    //////////////////////////////////////////////////////

    fn distribute_yield(env: Env, caller: Address) {
        caller.require_auth();

        let asset: AssetDefinition = Self::fetch_asset_data(&env);

        if asset.contract_type == ContractType::LT || asset.contract_type == ContractType::PT {
            let registry = get_registry(&env);
            let reg_client = StblRegisterClient::new(&env, &registry);
            let treasury = reg_client.fetch_treasury();
            if caller != treasury {
                panic!("STBL_UnauthorizedCaller");
            }
        }
        let mut vault = get_vault_data(&env);

        let oracle = asset.oracle.clone().unwrap();
        let oracle_client = AssetOracleClient::new(&env, &oracle);

        let usd_value_now = oracle_client.fetch_forward_price(&vault.asset_deposit_net);

        if usd_value_now <= vault.deposit_value_usd {
            return; // no yield
        }

        let diff = usd_value_now - vault.deposit_value_usd;

        let (yield_usd, yield_fee_usd) = asset.calculate_yield_fee(diff);

        let yield_fee_asset = oracle_client.fetch_inverse_price(&yield_fee_usd);
        let yield_asset = oracle_client.fetch_inverse_price(&yield_usd);

        vault.yield_fees += yield_fee_asset;

        vault.asset_deposit_net -= yield_asset + yield_fee_asset;

        let distributor = asset.reward_distributor.unwrap();
        let distributor_client = YieldDistributorClient::new(&env, &distributor);

        let token_client = UsstTokenClient::new(&env, &asset.token.clone().unwrap());
        let token_decimals = token_client.decimals();

        let decimal_adjusted_yield_asset_value =
            DecimalConverter::convert_from_18_decimals(yield_asset, token_decimals);
        let _: () = token_client.approve(
            &env.current_contract_address(),               // token owner
            &distributor,                                  // token spender
            &(decimal_adjusted_yield_asset_value as i128), // fund amount
            &(env.ledger().max_live_until_ledger()),
        );

        distributor_client.distribute_reward(
            &env.current_contract_address(),
            &decimal_adjusted_yield_asset_value,
        );

        set_vault_data(&env, &vault);

        env.events().publish_event(&YieldDistributedEvent {
            token: asset.token.unwrap(),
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
            panic!("STBL_UnauthorizedCaller");
        }

        let asset_id = get_asset_id(&env);
        let asset: AssetDefinition = reg_client.fetch_asset_data(&asset_id).unwrap();

        let mut vault: VaultStruct = get_vault_data(&env);

        let total_fees =
            vault.deposit_fees + vault.withdraw_fees + vault.yield_fees + vault.insurance_fees;
        assert_eq!(total_fees != 0, true, "WithdrawFees: Zero Fees to withdraw");

        let token = asset.token.unwrap();
        let token_client = UsstTokenClient::new(&env, &token);
        let token_decimals = token_client.decimals();

        let decimal_adjusted_total_fees =
            DecimalConverter::convert_from_18_decimals(total_fees, token_decimals);
        token_client.transfer(
            &env.current_contract_address(),
            &treasury,
            &(decimal_adjusted_total_fees as i128),
        );

        env.events().publish_event(&FeesWithdrawnEvent {
            treasury,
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

        if asset.is_active() {
            panic!("STBL_AssetActive");
        }
        let vault: VaultStruct = get_vault_data(&env);

        let total_fees =
            vault.deposit_fees + vault.withdraw_fees + vault.yield_fees + vault.insurance_fees;
        assert_eq!(
            total_fees == 0,
            true,
            "EmergencyWithdraw: Can not continue due to non-zero Fees"
        );

        let token = asset.token.unwrap();
        let token_client = UsstTokenClient::new(&env, &token);

        let balance = token_client.balance(&env.current_contract_address());

        token_client.transfer(&env.current_contract_address(), &treasury, &balance);

        env.events().publish_event(&EmergencyFundsWithdrawEvent {
            amount: balance as u128,
        });
    }

    // ---------- views ----------
    fn version(env: Env) -> u64 {
        get_version(&env)
    }

    fn fetch_asset_id(env: Env) -> u64 {
        get_asset_id(&env)
    }

    fn fetch_registry(env: Env) -> Address {
        get_registry(&env)
    }

    fn fetch_vault_data(env: Env) -> VaultStruct {
        get_vault_data(&env)
    }

    fn calculate_price_differentiation(env: Env) -> u128 {
        Self::calculate_price_differentiation_internal(&env)
    }
}

#[cfg(feature = "test-contract")]
mod test;
