#![cfg(test)]

pub const ADMIN: &str = "GABE6NH6YU2TQWQGKPHBQ52F5YTT5LZCML6OSK7FTE4Q2BXI3D4KGCLL";
pub const TREASURY: &str = "GAIH3ULLFQ4DGSECF2AR555KZ4KNDGEKN4AFI4SU2M7B43MGK3QJZNSR";
pub const ALICE: &str = "GCLZMXG5SN7SFXBBJR7CBH3H6N4OZ6WMDP3YFEUGYCOQRWLFMFPHJN23";
pub const BOB: &str = "GCAW53HSGW6IM2XOJDSPNZEYJLLFKIBXH2TLIQE7XG2AELKYSJ2D2E3J";
pub const UNAUTHORIZED_USER: &str = "GDFRU4RUDYDHREKKPVQ7YFQ7PB5RZC3I2K2NMHF4NXDVWGGFUGCNOIF5";

use soroban_sdk::{Address, Env, String};

use register::StblRegisterClient;
use stbl_core::StblCore;
use stbl_core_interfaces::{access_control::AccessControlClient, stbl_token::StblTokenClient};
use stbl_core_types::MINTER_ROLE;

#[derive(Clone)]
pub struct TestIntegratedSystem {
    pub env: Env,

    pub admin: Address,
    pub treasury: Address,

    pub alice: Address,
    pub bob: Address,
    pub unauthorized_user: Address,

    pub registry: Address,
    pub core: Address,
    pub usst: Address,
    pub yld: Address,
}

impl TestIntegratedSystem {
    pub fn deploy() -> Self {
        let env = Env::default();
        env.mock_all_auths(); // allow require_auth() checks in constructor/init

        // --- Accounts ---
        let admin = Address::from_str(&env, ADMIN);
        let treasury = Address::from_str(&env, TREASURY);
        let alice = Address::from_str(&env, ALICE);
        let bob = Address::from_str(&env, BOB);
        let unauthorized_user = Address::from_str(&env, UNAUTHORIZED_USER);

        // --- Tokens ---
        let usst = env.register(usst_token::UsstToken, (admin.clone(),));
        let base_uri: String = String::from_str(&env, "baase_uri");
        let yld = env.register(yld_token::YldToken, (admin.clone(), base_uri));

        // --- Registry ---
        let registry = env.register(
            register::StblRegister,
            (admin.clone(), yld.clone(), usst.clone()),
        );
        let registry_client = StblRegisterClient::new(&env, &registry);
        registry_client.set_treasury(&admin, &treasury);

        // --- Core ---
        let core = env.register(StblCore, (admin.clone(), registry.clone()));
        registry_client.set_core(&admin, &core);

        let usst_token_client = AccessControlClient::new(&env, &usst);
        usst_token_client.grant_role(&admin, &core, &String::from_str(&env, MINTER_ROLE));

        let yld_token_client = AccessControlClient::new(&env, &yld);
        yld_token_client.grant_role(&admin, &core, &String::from_str(&env, MINTER_ROLE));
        Self {
            env,
            admin,
            treasury,
            alice,
            bob,
            unauthorized_user,
            registry,
            core,
            usst,
            yld,
        }
    }

    pub fn mint_tokens(&self, token_address: &Address) {
        let env = &self.env;

        // --- Accounts ---
        let admin = Address::from_str(&env, ADMIN);
        let alice = Address::from_str(&env, ALICE);
        let bob = Address::from_str(&env, BOB);
        let token_client = StblTokenClient::new(env, token_address);

        // Alice User
        let before_balance: i128 = token_client.balance(&alice);
        let amount = u128::pow(10, 21);
        token_client.mint(&admin, &alice, &amount);
        let after_balance: i128 = token_client.balance(&alice);
        assert_eq!(after_balance - before_balance, amount as i128);

        // Bob User
        let before_balance: i128 = token_client.balance(&bob);
        let amount = u128::pow(10, 21);
        token_client.mint(&admin, &bob, &amount);
        let after_balance: i128 = token_client.balance(&bob);
        assert_eq!(after_balance - before_balance, amount as i128);
    }

    pub fn grant_minting_access(&self, token_address: &Address, minter: &Address) {
        let env = &self.env;

        let admin = Address::from_str(&env, ADMIN);
        let token_client = AccessControlClient::new(env, token_address);

        token_client.grant_role(&admin, minter, &String::from_str(env, MINTER_ROLE));
    }
}

pub mod setup;
pub mod test;
