#![no_std]
use crate::{
    errors::CustomContractError,
    events::{BurnEvent, ContractUpgradedEvent, MintEvent, NFTDisabled, NFTEnabled},
};
use access_control::{impl_access_control_for, AccessControl};
use pauser::{impl_pauser_for, Pauser};
use soroban_sdk::{
    contract, contractimpl, contracttype, panic_with_error, Address, Bytes, BytesN, Env, String,
};
use stbl_core_types::{
    asset_definition::YLDMetadata,
    utils::{touch_instance, touch_persistent},
    DEFAULT_ADMIN_ROLE, ISSUER_ROLE, MINTER_ROLE, PAUSE_ROLE, UPGRADER_ROLE,
};
use stellar_tokens::non_fungible::{Base, NonFungibleToken};

pub(crate) mod errors;
pub mod events;

/// Internal storage keys
#[derive(Clone)]
#[contracttype]
pub enum DataKey {
    Version,
    NftCtr,
    // mapping(uint256 => YLD_Metadata) private nftMetaData;
    NftMetaData(u32),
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

fn get_nft_counter(env: &Env) -> u32 {
    let key = DataKey::NftCtr;
    match env.storage().instance().get(&key) {
        Some(value) => {
            touch_instance(env);
            value
        }
        None => 0,
    }
}

fn increase_nft_counter(env: &Env) -> u32 {
    let key = DataKey::NftCtr;
    let current_nft_counter = get_nft_counter(env);
    env.storage()
        .instance()
        .set(&key, &(current_nft_counter + 1));
    touch_instance(env);
    current_nft_counter + 1
}

fn set_yld_metadata(env: &Env, token_id: u32, metadata: &YLDMetadata) {
    let key = DataKey::NftMetaData(token_id);
    env.storage().persistent().set(&key, metadata);
    touch_persistent(env, &key);
}

fn get_yld_metadata(env: &Env, token_id: u32) -> Option<YLDMetadata> {
    let key = DataKey::NftMetaData(token_id);
    match env.storage().persistent().get(&key) {
        Some(value) => {
            touch_persistent(env, &key);
            Some(value)
        }
        None => None,
    }
}

// YLD Metadata Modifier
fn is_yld_transferable(env: &Env, token_id: u32) -> YLDMetadata {
    let is_yld_metadata = get_yld_metadata(&env, token_id);
    if is_yld_metadata.is_none() {
        panic_with_error!(env, CustomContractError::YldNotFound);
    }
    let yld_metadata: YLDMetadata = is_yld_metadata.unwrap();

    if yld_metadata.is_disabled == true {
        panic_with_error!(env, CustomContractError::YldDisabled);
    }
    yld_metadata
}

// ----------------- main contract -----------------

#[contract]
pub struct YldToken;

#[contractimpl]
impl YldToken {
    pub fn __constructor(env: Env, caller: Address, base_uri: String) {
        caller.require_auth();
        AccessControl::init_access_control(&env, &caller);
        AccessControl::_grant_role(&env, &caller, &String::from_str(&env, UPGRADER_ROLE));
        Pauser::init_pauser(&env);

        set_version(&env, 1);
        Base::set_metadata(
            &env,
            base_uri,
            String::from_str(&env, "STBL_YLD - Yield Bearing NFT"),
            String::from_str(&env, "YLD"),
        );
    }

    /// Authorizes contract upgrades and increments version counter
    pub fn upgrade(env: Env, caller: Address, new_wasm_hash: BytesN<32>) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, UPGRADER_ROLE));

        let ver = get_version(&env);

        env.deployer()
            .update_current_contract_wasm(new_wasm_hash.clone());
        set_version(&env, ver + 1);
        env.events().publish_event(&ContractUpgradedEvent {
            new_impl: new_wasm_hash,
        });
    }

    // ---------- views ----------
    pub fn get_token_url(env: Env, token_id: String) -> String {
        let base_uri: String = Base::get_metadata(&env).base_uri;

        let mut bytes = Bytes::new(&env);
        bytes.append(&base_uri.to_bytes());

        bytes.append(&String::from_str(&env, "/").to_bytes());
        bytes.append(&token_id.to_bytes());
        bytes.to_string()
    }

    pub fn get_nft_data(env: Env, token_id: u32) -> Option<YLDMetadata> {
        get_yld_metadata(&env, token_id)
    }

    pub fn get_nft_counter(env: Env) -> u32 {
        get_nft_counter(&env)
    }

    pub fn version(env: Env) -> u64 {
        get_version(&env)
    }

    // ---------- Asset Manage Calls ----------

    /// set_base_uri: updating base_uri of YLD Metadata NFT
    pub fn set_base_uri(env: Env, caller: Address, base_uri: String) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, DEFAULT_ADMIN_ROLE));

        let metadata = Base::get_metadata(&env);
        Base::set_metadata(&env, base_uri, metadata.name.clone(), metadata.symbol);
    }

    fn u32_to_ascii(env: &Env, mut n: u32) -> Bytes {
        // Max u32 = 10 digits
        let mut buf = [0u8; 10];
        let mut i = 10;

        if n == 0 {
            return Bytes::from_slice(env, b"0");
        }

        while n > 0 {
            i -= 1;
            buf[i] = b'0' + (n % 10) as u8;
            n /= 10;
        }

        Bytes::from_slice(env, &buf[i..])
    }

    fn build_token_uri(env: &Env, nft_ctr: u32) -> String {
        let base_uri: String = Base::base_uri(env);
        let mut bytes = base_uri.to_bytes();
        bytes.append(&String::from_str(&env, "/").to_bytes());

        // 2. Convert token_id → String → Bytes
        let ctr_bytes = Self::u32_to_ascii(env, nft_ctr);
        bytes.append(&ctr_bytes);
        bytes.to_string()
    }
    /// mint: Mints a new yield-bearing NFT token
    pub fn mint(env: Env, caller: Address, to: Address, mut yld_metadata: YLDMetadata) -> u32 {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, MINTER_ROLE));
        Pauser::when_not_paused(&env);

        let nft_counter: u32 = increase_nft_counter(&env);
        Base::mint(&env, &to, nft_counter as u32);

        yld_metadata.uri = Self::build_token_uri(&env, nft_counter);
        set_yld_metadata(&env, nft_counter, &yld_metadata);

        env.events().publish_event(&MintEvent {
            to,
            token_id: nft_counter,
            asset_id: yld_metadata.asset_id,
        });
        nft_counter
    }

    /// burn: Burns an NFT permanently
    pub fn burn(env: Env, caller: Address, from: Address, token_id: u32) {
        AccessControl::require_role(&env, &caller, &String::from_str(&env, MINTER_ROLE));
        Pauser::when_not_paused(&env);

        let mut yld_metadata: YLDMetadata = is_yld_transferable(&env, token_id);
        if Base::owner_of(&env, token_id) != from {
            panic_with_error!(env, CustomContractError::YldNotOwner);
        }

        Base::burn_from(&env, &caller, &from, token_id);
        yld_metadata.is_disabled = true;
        set_yld_metadata(&env, token_id, &yld_metadata);
        env.events().publish_event(&BurnEvent {
            from,
            token_id,
            asset_id: yld_metadata.asset_id,
        });
    }

    /// disable_blacklist: Disables an NFT, preventing transfers while maintaining ownership
    pub fn disable_nft(env: Env, caller: Address, token_id: u32) {
        caller.require_auth();
        if !AccessControl::has_role(&env, &caller, &String::from_str(&env, DEFAULT_ADMIN_ROLE))
            && !AccessControl::has_role(&env, &caller, &String::from_str(&env, ISSUER_ROLE))
        {
            panic_with_error!(env, CustomContractError::UnauthorizedCaller);
        }
        Pauser::when_not_paused(&env);

        let is_yld_metadata = get_yld_metadata(&env, token_id);
        if is_yld_metadata.is_none() {
            panic_with_error!(env, CustomContractError::YldNotFound);
        }
        let mut yld_metadata: YLDMetadata = is_yld_metadata.unwrap();

        if yld_metadata.is_disabled == true {
            panic_with_error!(env, CustomContractError::YldAlreadyDisabled);
        }
        yld_metadata.is_disabled = true;
        set_yld_metadata(&env, token_id, &yld_metadata);
        env.events().publish_event(&NFTDisabled { token_id });
    }

    /// enable_nft: Enables a previously disabled NFT, allowing transfers again
    pub fn enable_nft(env: Env, caller: Address, token_id: u32) {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, DEFAULT_ADMIN_ROLE));
        Pauser::when_not_paused(&env);

        let is_yld_metadata = get_yld_metadata(&env, token_id);
        if is_yld_metadata.is_none() {
            panic_with_error!(env, CustomContractError::YldNotFound);
        }
        let mut yld_metadata: YLDMetadata = is_yld_metadata.unwrap();

        if yld_metadata.is_disabled == false {
            panic_with_error!(env, CustomContractError::YldAlreadyEnabled);
        }
        yld_metadata.is_disabled = false;
        set_yld_metadata(&env, token_id, &yld_metadata);
        env.events().publish_event(&NFTEnabled { token_id });
    }
}

#[contractimpl]
impl NonFungibleToken for YldToken {
    type ContractType = Base;

    // ✅ OVERRIDDEN
    fn transfer(env: &Env, from: Address, to: Address, token_id: u32) {
        // ---- custom rules ----
        Pauser::when_not_paused(&env);
        let _: YLDMetadata = is_yld_transferable(&env, token_id);

        // ---- call base implementation ----
        Base::transfer(&env, &from, &to, token_id);
    }

    // ✅ OVERRIDDEN
    fn transfer_from(env: &Env, spender: Address, from: Address, to: Address, token_id: u32) {
        // ---- custom rules ----
        Pauser::when_not_paused(&env);
        let _: YLDMetadata = is_yld_transferable(&env, token_id);

        // ---- call base implementation ----
        Base::transfer_from(env, &spender, &from, &to, token_id);
    }

    fn balance(e: &Env, account: Address) -> u32 {
        Base::balance(e, &account)
    }

    fn owner_of(e: &Env, token_id: u32) -> Address {
        Base::owner_of(e, token_id)
    }

    fn approve(
        e: &Env,
        approver: Address,
        approved: Address,
        token_id: u32,
        live_until_ledger: u32,
    ) {
        Base::approve(e, &approver, &approved, token_id, live_until_ledger)
    }

    fn approve_for_all(e: &Env, owner: Address, operator: Address, live_until_ledger: u32) {
        Base::approve_for_all(e, &owner, &operator, live_until_ledger)
    }

    fn get_approved(e: &Env, token_id: u32) -> Option<Address> {
        Base::get_approved(e, token_id)
    }

    fn is_approved_for_all(e: &Env, owner: Address, operator: Address) -> bool {
        Base::is_approved_for_all(e, &owner, &operator)
    }

    fn name(e: &Env) -> String {
        Base::name(e)
    }

    fn symbol(e: &Env) -> String {
        Base::symbol(e)
    }

    fn token_uri(e: &Env, token_id: u32) -> String {
        Base::token_uri(e, token_id)
    }
}

impl_access_control_for!(YldToken);
impl_pauser_for!(YldToken, PAUSE_ROLE);

mod test;
