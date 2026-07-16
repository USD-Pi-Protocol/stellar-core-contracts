pub const ADMIN: &str = "GABE6NH6YU2TQWQGKPHBQ52F5YTT5LZCML6OSK7FTE4Q2BXI3D4KGCLL";
pub const TREASURY: &str = "GAIH3ULLFQ4DGSECF2AR555KZ4KNDGEKN4AFI4SU2M7B43MGK3QJZNSR";
pub const ALICE: &str = "GCLZMXG5SN7SFXBBJR7CBH3H6N4OZ6WMDP3YFEUGYCOQRWLFMFPHJN23";
pub const BOB: &str = "GCAW53HSGW6IM2XOJDSPNZEYJLLFKIBXH2TLIQE7XG2AELKYSJ2D2E3J";
pub const UNAUTHORIZED_USER: &str = "GDFRU4RUDYDHREKKPVQ7YFQ7PB5RZC3I2K2NMHF4NXDVWGGFUGCNOIF5";

use soroban_sdk::{vec, Address, Bytes, Env, String, Vec};

use asset_oracle::AssetOracleClient;
use register::StblRegisterClient;
use stbl_core::StblCore;
use stbl_core_interfaces::{access_control::AccessControlClient, stbl_token::StblTokenClient};
use stbl_core_types::{EXECUTOR_ROLE, ISSUER_ROLE, MINTER_ROLE};
use usdy_rwa_oracle::UsdyOracleClient;

// ── Soroban Mainnet limits (Protocol 22) ─────────────────────────────────────
const MAINNET_CPU: u64 = 100_000_000;
const MAINNET_MEM: u64 = 41_943_040; // ~40 MB

pub fn cost_report(env: &Env, label: &str) {
    let cpu: u64 = env.cost_estimate().budget().cpu_instruction_cost();
    let mem: u64 = env.cost_estimate().budget().memory_bytes_cost();
    let cpu_pct = cpu as f64 / MAINNET_CPU as f64 * 100.0;
    let mem_pct = mem as f64 / MAINNET_MEM as f64 * 100.0;
    println!();
    println!("⛽ Cost: {}", label);
    println!(
        "   CPU  {:>12} / {:>11}  = {:.3}%  (budget left: {:.2}%)",
        cpu,
        MAINNET_CPU,
        cpu_pct,
        100.0 - cpu_pct
    );
    println!(
        "   MEM  {:>12} / {:>11}  = {:.3}%  (budget left: {:.2}%)",
        mem,
        MAINNET_MEM,
        mem_pct,
        100.0 - mem_pct
    );
    if cpu_pct > 50.0 {
        println!("   ⚠️  CPU > 50% of mainnet limit");
    }
    if mem_pct > 50.0 {
        println!("   ⚠️  MEM > 50% of mainnet limit");
    }
}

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
        let usst = env.register(usst_token::UsstToken, (admin.clone(), None::<u32>));
        let base_uri: String = String::from_str(&env, "base_uri");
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

    pub fn deploy_and_setup_asset(&self, asset_name: String, description: String) -> u64 {
        let system = self;
        let env = &system.env;

        let register_client = register::StblRegisterClient::new(env, &system.registry);

        let token_decimals: u32 = 18;
        let token = env.register(
            stbl_token::StblToken,
            (
                system.admin.clone(),
                description.clone(),
                asset_name.clone(),
                token_decimals,
            ),
        );
        system.grant_minting_access(&token, &system.admin);
        // log!(env, "Deployed Token {:?}", token);
        // 1️⃣ Add asset
        let asset_id: u64 =
            register_client.add_asset(&system.admin, &asset_name, &description, &1, &2, &true);
        assert_eq!(asset_id, 1);

        // --- Asset contracts ---
        let init_price_decimal: u32 = 9;
        let init_price_threshold: u64 = 60;
        let (rwa_oracle, _) = self.deploy_usdy_oracle(
            &token,
            1000_000_000,
            init_price_decimal,
            init_price_threshold,
        );
        let oracle = env.register(
            asset_oracle::AssetOracle,
            (
                system.admin.clone(),
                rwa_oracle.clone(),
                &init_price_decimal,
                &init_price_threshold,
            ),
        );
        let oracle_client = AssetOracleClient::new(env, &oracle);
        oracle_client.setup_asset(&system.admin, &token);

        let issuer = env.register(
            asset_issuer::AssetIssuer,
            (system.admin.clone(), system.registry.clone(), asset_id),
        );

        let distributor = env.register(
            asset_yield_distributor::AssetYieldDistributor,
            (system.admin.clone(), system.registry.clone(), asset_id),
        );

        let fees: Vec<u128> = vec![env, 10, 10, 10, 10];
        // // 2️⃣ Setup asset
        register_client.setup_asset(
            &system.admin,
            &asset_id,
            &vec![
                &env,
                token.clone(),
                issuer.clone(),
                distributor.clone(),
                oracle.clone(),
            ],
            &10,
            &u128::pow(10, 24),
            &fees,
            &7200,
            &3600,
            &Bytes::new(env),
        );
        asset_id
    }

    pub fn mint_tokens(&self, token_address: &Address) {
        let env = &self.env;

        // --- Accounts ---
        let token_client = StblTokenClient::new(env, token_address);

        // Alice User
        let before_balance: i128 = token_client.balance(&self.alice);
        let amount = u128::pow(10, 21);
        token_client.mint(&self.admin, &self.alice, &amount);
        let after_balance: i128 = token_client.balance(&self.alice);
        assert_eq!(after_balance - before_balance, amount as i128);

        // Bob User
        let before_balance: i128 = token_client.balance(&self.bob);
        let amount = u128::pow(10, 21);
        token_client.mint(&self.admin, &self.bob, &amount);
        let after_balance: i128 = token_client.balance(&self.bob);
        assert_eq!(after_balance - before_balance, amount as i128);
    }

    pub fn mint_tokens_to_user(
        &self,
        token_address: &Address,
        user: &Address,
        amount: Option<u128>,
    ) {
        let env = &self.env;

        // --- Accounts ---
        let token_client = StblTokenClient::new(env, token_address);

        // Alice User
        let before_balance: i128 = token_client.balance(&user);
        let amount = amount.unwrap_or(u128::pow(10, 21));
        token_client.mint(&self.admin, &user, &amount);
        let after_balance: i128 = token_client.balance(&user);
        assert_eq!(after_balance - before_balance, amount as i128);
    }

    pub fn grant_minting_access(&self, token_address: &Address, minter: &Address) {
        let env = &self.env;

        let admin = Address::from_str(&env, ADMIN);
        let token_client = AccessControlClient::new(env, token_address);

        token_client.grant_role(&admin, minter, &String::from_str(env, MINTER_ROLE));
    }

    pub fn grant_issuer_role(&self, yld_address: &Address, issuer: &Address) {
        let env = &self.env;

        let admin = Address::from_str(&env, ADMIN);
        let token_client = AccessControlClient::new(env, yld_address);

        token_client.grant_role(&admin, issuer, &String::from_str(env, ISSUER_ROLE));
    }

    pub fn deploy_usdy_oracle(
        &self,
        asset_addr: &Address,
        initial_price: i128,
        decimals: u32,
        max_age_seconds: u64,
    ) -> (Address, UsdyOracleClient<'_>) {
        let env = &self.env;
        let usdy_max_age = if max_age_seconds > 1_209_600 {
            1_209_600
        } else {
            max_age_seconds
        };
        let oracle = env.register(
            usdy_rwa_oracle::UsdyOracle,
            (
                self.admin.clone(),
                asset_addr.clone(),
                initial_price,
                500u32,
                usdy_max_age,
                decimals,
            ),
        );
        let oracle_client = UsdyOracleClient::new(env, &oracle);
        oracle_client.grant_role(
            &self.admin,
            &self.admin,
            &String::from_str(env, EXECUTOR_ROLE),
        );
        (oracle, oracle_client)
    }

    pub fn update_usdy_price(&self, oracle_client: &UsdyOracleClient, price: i128) {
        oracle_client.update_price(&self.admin, &price);
    }
}
