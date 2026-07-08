#!/usr/bin/env node

// ============================================================================
// STBL Protocol — CLI
//
// Required env (all commands):
//   SOURCE_SECRET         — operator Stellar secret key
//   NETWORK               — "testnet" | "mainnet"
//
// Optional env (all commands):
//   TAG                   — deployment tag (default: "testing")
//   DEPLOYMENT_FILE_PATH  — path to deployments JSON (default: ./deployments.json)
// ============================================================================

import { Command, Option } from "commander";

import { main as grantRole } from "./access-control/grant-role";
import { main as revokeRole } from "./access-control/revoke-role";
import { main as hasRole } from "./access-control/has-role";
import { main as pause } from "./emergency/pause";
import { main as disableAsset } from "./emergency/disable-asset";
import { main as emergencyWithdraw } from "./emergency/emergency-withdraw";
import { main as distributeYield } from "./execution/distribute-yield";
import { main as withdrawFees } from "./execution/withdraw-fees";
import { main as withdraw } from "./execution/withdraw";
import { main as mintTokens } from "./execution/mint-tokens";
import { main as registryInfo } from "./queries/fetch-registry-info";
import { main as deployCore } from "./deploy/core_deployer";
import { main as deployAsset } from "./deploy/asset_deployer";
import { main as deployUpgrader } from "./migration/deploy_upgrader_contract";
import { main as upgradeContract } from "./migration/upgrade_contract";

const program = new Command();
program
    .name("stbl")
    .description("STBL Protocol — Soroban contract operations CLI")
    .version("1.0.0");

// ============================================================================
// access-control
// ============================================================================

const ac = program.command("access-control").description("Role management on protocol contracts");

ac.command("grant-role")
    .description("Grant a role on one or more contracts")
    .addOption(
        new Option("-c, --contracts <names...>", "Contract name(s) from deployments file")
            .argParser((v, prev: string[]) => (prev ?? []).concat(v))
            .makeOptionMandatory()
    )
    .addOption(
        new Option("-r, --role <role>", "Role to grant e.g. MINTER_ROLE").makeOptionMandatory()
    )
    .addOption(
        new Option("-a, --receiver <address>", "Address to receive the role (defaults to caller)")
    )
    .addHelpText(
        "after",
        `
Examples:
  NETWORK=mainnet TAG=mainnet bun run cli access-control grant-role -c RegisterContract -r REGISTER_ROLE
  NETWORK=mainnet TAG=mainnet bun run cli access-control grant-role -c UsstToken YldToken -r MINTER_ROLE -a GABCD...`
    )
    .action((opts) => grantRole(opts));

ac.command("revoke-role")
    .description("Revoke a role from an address on one or more contracts")
    .addOption(
        new Option("-c, --contracts <names...>", "Contract name(s) from deployments file")
            .argParser((v, prev: string[]) => (prev ?? []).concat(v))
            .makeOptionMandatory()
    )
    .addOption(new Option("-r, --role <role>", "Role to revoke").makeOptionMandatory())
    .addOption(
        new Option(
            "-a, --receiver <address>",
            "Address to revoke the role from"
        ).makeOptionMandatory()
    )
    .addHelpText(
        "after",
        `
Examples:
  NETWORK=mainnet TAG=mainnet bun run cli access-control revoke-role -c UsstToken -r MINTER_ROLE -a GABCD...`
    )
    .action((opts) => revokeRole(opts));

ac.command("has-role")
    .description("Check whether an address holds a role on one or more contracts")
    .addOption(
        new Option("-c, --contracts <names...>", "Contract name(s) from deployments file")
            .argParser((v, prev: string[]) => (prev ?? []).concat(v))
            .makeOptionMandatory()
    )
    .addOption(
        new Option("-r, --roles <roles...>", "Role name(s) to check")
            .argParser((v, prev: string[]) => (prev ?? []).concat(v))
            .makeOptionMandatory()
    )
    .addOption(new Option("-a, --account <address>", "Address to check (defaults to caller)"))
    .addHelpText(
        "after",
        `
Examples:
  NETWORK=mainnet TAG=mainnet bun run cli access-control has-role -c CoreContract -r DEFAULT_ADMIN_ROLE MINTER_ROLE`
    )
    .action((opts) => hasRole(opts));

// ============================================================================
// emergency
// ============================================================================

const em = program.command("emergency").description("Emergency operations");

em.command("pause")
    .description("Pause protocol minting/burning on USST and YLD")
    .action(() => {
        process.env.ACTION_NAME = "pause";
        return pause();
    });

em.command("unpause")
    .description("Unpause USST and YLD")
    .action(() => {
        process.env.ACTION_NAME = "unpause";
        return pause();
    });

em.command("disable-asset")
    .description("Block new deposits for an asset")
    .addOption(new Option("-i, --asset-id <id>", "Numeric asset ID").makeOptionMandatory())
    .addHelpText(
        "after",
        `
Examples:
  NETWORK=mainnet TAG=mainnet bun run cli emergency disable-asset -i 1`
    )
    .action((opts) => {
        process.env.ASSET_ID = opts.assetId;
        process.env.ACTION_NAME = "disable_asset";
        return disableAsset();
    });

em.command("enable-asset")
    .description("Re-enable deposits for a previously disabled asset")
    .addOption(new Option("-i, --asset-id <id>", "Numeric asset ID").makeOptionMandatory())
    .action((opts) => {
        process.env.ASSET_ID = opts.assetId;
        process.env.ACTION_NAME = "enable_asset";
        return disableAsset();
    });

em.command("emergency-stop")
    .description("Permanently stop an asset — IRREVERSIBLE")
    .addOption(new Option("-i, --asset-id <id>", "Numeric asset ID").makeOptionMandatory())
    .addHelpText(
        "after",
        `
Examples:
  NETWORK=mainnet TAG=mainnet bun run cli emergency emergency-stop -i 1`
    )
    .action((opts) => {
        process.env.ASSET_ID = opts.assetId;
        process.env.ACTION_NAME = "emergency_stop";
        return emergencyWithdraw();
    });

em.command("emergency-withdraw")
    .description("Drain collateral for a token ID after emergency-stop")
    .addOption(new Option("-i, --asset-id <id>", "Numeric asset ID").makeOptionMandatory())
    .addOption(new Option("-t, --token-id <id>", "YLD token ID to drain").makeOptionMandatory())
    .addHelpText(
        "after",
        `
Examples:
  NETWORK=mainnet TAG=mainnet bun run cli emergency emergency-withdraw -i 1 -t 42`
    )
    .action((opts) => {
        process.env.ASSET_ID = opts.assetId;
        process.env.TOKEN_ID = opts.tokenId;
        process.env.ACTION_NAME = "emergency_withdraw";
        return emergencyWithdraw();
    });

// ============================================================================
// execution
// ============================================================================

const ex = program
    .command("execution")
    .description("Protocol execution: yield, fees, withdraw, deposit");

ex.command("distribute-yield")
    .description("Trigger yield distribution on a YieldDistributor")
    .addOption(new Option("-i, --asset-id <id>", "Asset ID").makeOptionMandatory())
    .addOption(
        new Option(
            "-m, --amount <amount>",
            "Reward amount in token base units (u128)"
        ).makeOptionMandatory()
    )
    .addHelpText(
        "after",
        `
Examples:
  NETWORK=mainnet TAG=mainnet bun run cli execution distribute-yield -i 1 -m 1000000000`
    )
    .action((opts) => {
        process.env.ASSET_ID = opts.assetId;
        process.env.REWARD_AMOUNT = opts.amount;
        return distributeYield();
    });

ex.command("withdraw-fees")
    .description("Sweep accumulated fees from Issuer(s) to treasury")
    .addOption(new Option("-i, --asset-id <id>", "Asset ID (omit to sweep all)"))
    .addHelpText(
        "after",
        `
Examples:
  NETWORK=mainnet TAG=mainnet bun run cli execution withdraw-fees        # all issuers
  NETWORK=mainnet TAG=mainnet bun run
 cli execution withdraw-fees -i 1   # asset 1 only`
    )
    .action((opts) => {
        if (opts.assetId) process.env.ASSET_ID = opts.assetId;
        return withdrawFees();
    });

ex.command("withdraw")
    .description("Withdraw a position (burns YLD NFT, returns collateral)")
    .addOption(new Option("-i, --asset-id <id>", "Asset ID").makeOptionMandatory())
    .addOption(new Option("-t, --token-id <id>", "YLD NFT token ID").makeOptionMandatory())
    .addOption(
        new Option("-m, --min-receive <amount>", "Min collateral to receive (u128)").default("0")
    )
    .addHelpText(
        "after",
        `
Examples:
  NETWORK=mainnet TAG=mainnet bun run cli execution withdraw -i 1 -t 7`
    )
    .action((opts) => {
        process.env.ASSET_ID = opts.assetId;
        process.env.TOKEN_ID = opts.tokenId;
        process.env.MIN_ASSET_RECEIVE = opts.minReceive;
        return withdraw();
    });

ex.command("mint-tokens")
    .description("Mint tokens to an address (dev/testnet only)")
    .addOption(
        new Option("-c, --contracts <names...>", "Token contract name(s)")
            .argParser((v, prev: string[]) => (prev ?? []).concat(v))
            .makeOptionMandatory()
    )
    .addOption(new Option("-a, --to <address>", "Recipient address").makeOptionMandatory())
    .addOption(
        new Option(
            "-m, --amount <amount>",
            "Whole-unit amount (decimals applied automatically)"
        ).makeOptionMandatory()
    )
    .addHelpText(
        "after",
        `
Examples:
  NETWORK=testnet TAG=indexing1 bun run cli execution mint-tokens -c UsstToken -a GABCD... -m 1000`
    )
    .action((opts) =>
        mintTokens({ contracts: opts.contracts, to: opts.to, amount: Number(opts.amount) })
    );

// ============================================================================
// query
// ============================================================================

const qy = program.command("query").description("Read on-chain state");

qy.command("registry-info")
    .description("Print RegisterContract state: counters, tokens, treasury, version, all assets")
    .addHelpText(
        "after",
        `
Examples:
  NETWORK=mainnet TAG=mainnet bun run cli query registry-info
  # SOURCE_SECRET is not required for queries — public data only`
    )
    .action(() => registryInfo());

qy.command("has-role")
    .description("Check roles on-chain")
    .addOption(
        new Option("-c, --contracts <names...>", "Contract name(s)")
            .argParser((v, prev: string[]) => (prev ?? []).concat(v))
            .makeOptionMandatory()
    )
    .addOption(
        new Option("-r, --roles <roles...>", "Role name(s) to check")
            .argParser((v, prev: string[]) => (prev ?? []).concat(v))
            .makeOptionMandatory()
    )
    .addOption(new Option("-a, --account <address>", "Address to check (defaults to caller)"))
    .action((opts) => hasRole(opts));

// ============================================================================
// deploy
// ============================================================================

const dp = program.command("deploy").description("Deploy protocol contracts");

dp.command("core")
    .description("Deploy USST, YLD, Register, and Core in sequence")
    .addOption(
        new Option(
            "-b, --base-path <path>",
            "Directory with compiled .wasm files"
        ).makeOptionMandatory()
    )
    .addOption(new Option("--yld-base-uri <uri>", "Base URI for YLD metadata").default(""))
    .addHelpText(
        "after",
        `
Examples:
  NETWORK=testnet TAG=indexing1 SOURCE_SECRET=S... bun run cli deploy core -b ./target/wasm32`
    )
    .action((opts) => {
        process.env.BASE_PATH = opts.basePath;
        process.env.YLD_BASE_URI = opts.yldBaseUri;
        return deployCore();
    });

dp.command("asset")
    .description("Register and deploy all contracts for a new collateral asset")
    .addOption(
        new Option(
            "-b, --base-path <path>",
            "Directory with compiled .wasm files"
        ).makeOptionMandatory()
    )
    .addOption(new Option("--asset-name <name>", "Human-readable asset name").makeOptionMandatory())
    .addOption(new Option("--asset-description <desc>", "Asset description").makeOptionMandatory())
    .addOption(new Option("--asset-type <type>", "Asset type (u32)").makeOptionMandatory())
    .addOption(new Option("--contract-type <type>", "Contract type (u32)").makeOptionMandatory())
    .addOption(new Option("--asset-id <id>", "Reuse an existing asset ID"))
    .addOption(new Option("--token-address <addr>", "Existing collateral token (skip deployment)"))
    .addOption(new Option("--token-name <name>", "Token name (if deploying new)"))
    .addOption(new Option("--token-symbol <sym>", "Token symbol (if deploying new)"))
    .addOption(new Option("--token-decimals <n>", "Token decimals (if deploying new)"))
    .addOption(new Option("--oracle-address <addr>", "Reuse an existing RWA oracle"))
    .addOption(new Option("--oracle-price-decimals <n>", "Oracle price decimals").default("9"))
    .addOption(
        new Option("--oracle-price-threshold <n>", "Staleness threshold in seconds").default(
            "2592000"
        )
    )
    .addOption(new Option("--asset-price <n>", "Initial price (base units)").default("1000000000"))
    .addOption(new Option("--usdy-max-deviation-bps <n>", "Max deviation bps").default("500"))
    .addOption(new Option("--usdy-max-age-seconds <n>", "Max age seconds").default("604800"))
    .addOption(new Option("--deposit-fee <n>", "Deposit fee (u128)").default("0"))
    .addOption(new Option("--withdraw-fee <n>", "Withdraw fee (u128)").default("0"))
    .addOption(new Option("--insurance-fee <n>", "Insurance fee (u128)").default("0"))
    .addOption(new Option("--yield-fee <n>", "Yield fee (u128)").default("0"))
    .addOption(new Option("--hair-cut <n>", "Hair cut (u128)").default("0"))
    .addOption(new Option("--limit <n>", "Deposit limit (u128)").default("0"))
    .addOption(new Option("--duration <n>", "Lock duration seconds (u64)").default("0"))
    .addOption(new Option("--yield-duration <n>", "Yield duration seconds (u64)").default("0"))
    .addHelpText(
        "after",
        `
Examples:
  NETWORK=mainnet TAG=mainnet SOURCE_SECRET=S... bun run cli deploy asset \\
    -b ./target/wasm32 \\
    --asset-name USDY --asset-description "Ondo USDY" --asset-type 1 --contract-type 1 \\
    --token-address CD2HWOV... --oracle-address CAFLYLG...`
    )
    .action((opts) => {
        process.env.BASE_PATH = opts.basePath;
        process.env.ASSET_NAME = opts.assetName;
        process.env.ASSET_DESCRIPTION = opts.assetDescription;
        process.env.ASSET_TYPE = opts.assetType;
        process.env.CONTRACT_TYPE = opts.contractType;
        if (opts.assetId) process.env.ASSET_ID = opts.assetId;
        if (opts.tokenAddress) process.env.TOKEN_ADDRESS = opts.tokenAddress;
        if (opts.tokenName) process.env.TOKEN_NAME = opts.tokenName;
        if (opts.tokenSymbol) process.env.TOKEN_SYMBOL = opts.tokenSymbol;
        if (opts.tokenDecimals) process.env.TOKEN_DECIMALS = opts.tokenDecimals;
        if (opts.oracleAddress) process.env.ORACLE_ADDRESS = opts.oracleAddress;
        process.env.ORACLE_PRICE_DECIMALS = opts.oraclePriceDecimals;
        process.env.ORACLE_PRICE_THRESHOLD = opts.oraclePriceThreshold;
        process.env.ASSET_PRICE = opts.assetPrice;
        process.env.USDY_MAX_DEVIATION_BPS = opts.usdyMaxDeviationBps;
        process.env.USDY_MAX_AGE_SECONDS = opts.usdyMaxAgeSeconds;
        process.env.DEPOSIT_FEE = opts.depositFee;
        process.env.WITHDRAW_FEE = opts.withdrawFee;
        process.env.INSURANCE_FEE = opts.insuranceFee;
        process.env.YIELD_FEE = opts.yieldFee;
        process.env.HAIR_CUT = opts.hairCut;
        process.env.LIMIT = opts.limit;
        process.env.DURATION = opts.duration;
        process.env.YIELD_DURATION = opts.yieldDuration;
        return deployAsset();
    });

dp.command("upgrader")
    .description("Deploy the Upgrader contract and grant it UPGRADER_ROLE on Register")
    .addOption(
        new Option(
            "-b, --base-path <path>",
            "Directory with compiled .wasm files"
        ).makeOptionMandatory()
    )
    .addHelpText(
        "after",
        `
Examples:
  NETWORK=mainnet TAG=mainnet SOURCE_SECRET=S... bun run cli deploy upgrader -b ./target/wasm32`
    )
    .action((opts) => {
        process.env.BASE_PATH = opts.basePath;
        return deployUpgrader();
    });

dp.command("upgrade-contract")
    .description("Upgrade an existing contract instance to a new wasm")
    .addOption(
        new Option(
            "-b, --base-path <path>",
            "Directory with compiled .wasm files"
        ).makeOptionMandatory()
    )
    .addOption(
        new Option(
            "-c, --contract <name>",
            "Contract name from deployments file"
        ).makeOptionMandatory()
    )
    .addOption(
        new Option(
            "-w, --wasm-file <filename>",
            "Wasm filename e.g. register.wasm"
        ).makeOptionMandatory()
    )
    .addHelpText(
        "after",
        `
Examples:
  NETWORK=mainnet TAG=mainnet SOURCE_SECRET=S... bun run cli deploy upgrade-contract \\
    -b ./target/wasm32 -c RegisterContract -w register.wasm`
    )
    .action((opts) =>
        upgradeContract({
            contract: opts.contract,
            wasmFile: opts.wasmFile,
            basePath: opts.basePath,
        })
    );

// ============================================================================
// Parse
// ============================================================================

program.parse(process.argv);
