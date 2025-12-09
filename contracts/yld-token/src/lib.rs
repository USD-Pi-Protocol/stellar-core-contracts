#![no_std]
use crate::events::{BurnEvent, ContractUpgradedEvent, MintEvent, NFTDisabled, NFTEnabled};
use access_control::AccessControl;
use pauser::Pauser;
use soroban_sdk::{contract, contractimpl, contracttype, Address, Bytes, BytesN, Env, String};
use stbl_core_types::asset_definition::YLDMetadata;
use stellar_tokens::non_fungible::{Base, NonFungibleToken};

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

pub const DEFAULT_ADMIN_ROLE: &str = "DEFAULT_ADMIN_ROLE";
pub const PAUSE_ROLE: &str = "PAUSE_ROLE";
pub const MINTER_ROLE: &str = "MINTER_ROLE";
pub const UPGRADER_ROLE: &str = "UPGRADER_ROLE";
pub const MAX_CAP: u128 = 10u128.pow(28);

// ---------- small helpers for storage ----------

fn get_version(env: &Env) -> u64 {
    let key = DataKey::Version;
    env.storage().instance().get(&key).unwrap_or(0)
}

fn set_version(env: &Env, version: u64) {
    let key = DataKey::Version;
    env.storage().instance().set(&key, &version);
}

fn get_nft_counter(env: &Env) -> u32 {
    let key = DataKey::NftCtr;
    env.storage().instance().get(&key).unwrap_or(0)
}

fn increase_nft_counter(env: &Env) -> u32 {
    let key = DataKey::Version;
    let current_nft_counter = get_nft_counter(env);
    env.storage()
        .instance()
        .set(&key, &(current_nft_counter + 1));
    current_nft_counter + 1
}

fn set_yld_metadata(env: &Env, token_id: u32, metadata: &YLDMetadata) {
    env.storage()
        .instance()
        .set(&DataKey::NftMetaData(token_id), metadata);
}

fn get_yld_metadata(env: &Env, token_id: u32) -> Option<YLDMetadata> {
    env.storage()
        .instance()
        .get(&DataKey::NftMetaData(token_id))
}

// YLD Metadata Modifier
fn is_yld_transferable(env: &Env, token_id: u32) -> YLDMetadata {
    let is_yld_metadata = get_yld_metadata(&env, token_id);
    if is_yld_metadata.is_none() {
        panic!("YLD NFT not found");
    }
    let yld_metadata: YLDMetadata = is_yld_metadata.unwrap();

    if yld_metadata.is_disabled == true {
        panic!("STBL_YLD_Disabled");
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
        AccessControl::grant_role(
            &env,
            &caller,
            &caller,
            &String::from_str(&env, UPGRADER_ROLE),
        );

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

    /// mint: Mints a new yield-bearing NFT token
    pub fn mint(env: Env, caller: Address, to: Address, mut yld_metadata: YLDMetadata) -> u32 {
        caller.require_auth();
        AccessControl::require_role(&env, &caller, &String::from_str(&env, MINTER_ROLE));
        Pauser::when_not_paused(&env);

        let nft_counter: u32 = increase_nft_counter(&env);
        Base::mint(&env, &to, nft_counter as u32);

        yld_metadata.uri = String::from_str(&env, "EncodePackedURI");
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
        if Base::owner_of(&env, yld_metadata.asset_id as u32) != from {
            panic!("STBL_YLD_NotOwner");
        }

        Base::burn_from(&env, &caller, &from, yld_metadata.asset_id as u32);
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
        AccessControl::require_role(&env, &caller, &String::from_str(&env, DEFAULT_ADMIN_ROLE));
        Pauser::when_not_paused(&env);

        let is_yld_metadata = get_yld_metadata(&env, token_id);
        if is_yld_metadata.is_none() {
            panic!("YLD NFT not found");
        }
        let mut yld_metadata: YLDMetadata = is_yld_metadata.unwrap();

        if yld_metadata.is_disabled == true {
            panic!("STBL_YLD_AlreadyDisabled");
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
            panic!("YLD NFT not found");
        }
        let mut yld_metadata: YLDMetadata = is_yld_metadata.unwrap();

        if yld_metadata.is_disabled == false {
            panic!("STBL_YLD_AlreadyEnabled");
        }
        yld_metadata.is_disabled = false;
        set_yld_metadata(&env, token_id, &yld_metadata);
        env.events().publish_event(&NFTEnabled { token_id });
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
        AccessControl::require_role(&env, &caller, &String::from_str(&env, PAUSE_ROLE));
        Pauser::pause(&env, &caller);
        true
    }

    pub fn unpause(env: Env, caller: Address) -> bool {
        AccessControl::require_role(&env, &caller, &String::from_str(&env, PAUSE_ROLE));
        Pauser::unpause(&env, &caller);
        true
    }

    pub fn is_paused(env: Env) -> bool {
        Pauser::is_paused(&env)
    }
}

#[contractimpl]
impl NonFungibleToken for YldToken {
    type ContractType = Base;

    // ✅ OVERRIDDEN
    fn transfer(env: &Env, from: Address, to: Address, token_id: u32) {
        // ---- custom rules ----
        let _: YLDMetadata = is_yld_transferable(&env, token_id);

        // ---- call base implementation ----
        Base::transfer(&env, &from, &to, token_id);
    }

    // ✅ OVERRIDDEN
    fn transfer_from(env: &Env, spender: Address, from: Address, to: Address, token_id: u32) {
        // ---- custom rules ----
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

mod test;
