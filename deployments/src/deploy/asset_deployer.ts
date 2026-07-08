import { Keypair, nativeToScVal, xdr } from "@stellar/stellar-sdk";
import dotenv from "dotenv";
import { MultiContractDeployer } from "./multi-contract-deploy";
import {
    DeploymentConfig,
    getIssuerContractConfig,
    getOracleContractConfig,
    getStblTokenContractConfig,
    getUsdyOracleContractConfig,
    getYieldDistributorContractConfig,
} from "./contracts.configs";

// ============================================================================
// MAIN DEPLOYMENT SCRIPT => Asset Deployment
// ============================================================================

export async function main() {
    dotenv.config();

    let network: string = process.env.NETWORK || "";
    if (network != "testnet" && network != "mainnet") {
        throw new Error("Please provide correct NETWORK environment variable");
    }
    let basePath: string = process.env.BASE_PATH || "";
    let tag: string = process.env.TAG || "testing";
    // Configuration
    const config: DeploymentConfig = {
        network: network,
        deployerSecretKey: process.env.SOURCE_SECRET || "YOUR_SECRET_KEY",
        tag: tag,
        deploymentsFilePath: process.env.DEPLOYMENT_FILE_PATH || "./deployments.json",
    };

    if (config.deployerSecretKey === "YOUR_SECRET_KEY") {
        throw new Error("Please set DEPLOYER_SECRET_KEY environment variable");
    }

    // Initialize deployer
    const deployer = new MultiContractDeployer(config);
    await deployer.init();

    // Get deployer address for initialization
    const deployerAddress = deployer.getPublicAddress();
    console.log("Deployer Address", deployerAddress);

    // ========================================
    // OPTION 1: Deploy contracts one by one
    // ========================================
    console.log("🎯 Asset Deployment Strategy: One by one\n");

    let assetName: string = process.env.ASSET_NAME || "";
    let assetDescription: string = process.env.ASSET_DESCRIPTION || "";
    let assetType: string = process.env.ASSET_TYPE || "";
    let contractType: string = process.env.CONTRACT_TYPE || "";

    let isDeploymentPresent = deployer.deploymentManager.getDeployment(
        deployer.tag,
        deployer.network,
        "RegisterContract"
    );
    if (isDeploymentPresent === null) {
        console.log("❌ Register Deployment is not present, Asset Deployment cancelled.\n");
        return;
    }
    let registerAddress: string = isDeploymentPresent?.address;
    let assetId: number = 0;
    if (process.env.ASSET_ID !== "") {
        assetId = Number(process.env.ASSET_ID);
    }
    if (assetId == 0) {
        let constructorArgs: xdr.ScVal[] = [];
        constructorArgs.push(nativeToScVal(deployerAddress, { type: "address" }));
        constructorArgs.push(nativeToScVal(assetName, { type: "string" }));
        constructorArgs.push(nativeToScVal(assetDescription, { type: "string" }));
        constructorArgs.push(nativeToScVal(assetType, { type: "u32" }));
        constructorArgs.push(nativeToScVal(contractType, { type: "u32" }));
        constructorArgs.push(nativeToScVal(true, { type: "bool" }));

        await deployer.invokeContract(registerAddress, "add_asset", constructorArgs);

        let fetchCounterResponse = await deployer.readContract(
            registerAddress,
            "fetch_counter",
            []
        );
        assetId = fetchCounterResponse;
        console.log("AssetId ", assetId);
    } else {
    }
    let isAssetPresent = await deployer.readContract(registerAddress, "fetch_asset_data", [
        nativeToScVal(assetId, { type: "u64" }),
    ]);
    if (isAssetPresent === null) {
        console.log(
            "❌ Asset Data Not Found, Asset Deployment cancelled. AssetId =?",
            assetId,
            isAssetPresent
        );
        return;
    }
    if (isAssetPresent.status[0] !== "Initialized") {
        console.log(
            "❌ Asset Data is Already Initialized, Current Status =>",
            isAssetPresent.status[0]
        );
        return;
    }

    // ------------------------------------------------------------------
    // Resolve the collateral / RWA asset token address
    // ------------------------------------------------------------------
    // The real collateral asset (e.g. BENJI, USDY) is an external token that
    // already exists on-chain — we never deploy it ourselves. If
    // TOKEN_ADDRESS is set, reuse it and skip deployment entirely. The
    // deploy-a-token branch below only exists as a dev/testnet convenience
    // for when no real collateral token is available yet.
    let providedTokenAddress: string = process.env.TOKEN_ADDRESS || "";
    let tokenAddress: string;
    if (providedTokenAddress !== "") {
        console.log(
            "♻️  TOKEN_ADDRESS provided — reusing existing collateral token:",
            providedTokenAddress
        );
        tokenAddress = providedTokenAddress;
    } else {
        let tokenName: string = process.env.TOKEN_NAME || "";
        let tokenSymbol: string = process.env.TOKEN_SYMBOL || "";
        let tokenDecimals: string = process.env.TOKEN_DECIMALS || "";
        if (tokenName == "" || tokenSymbol == "" || tokenDecimals == "") {
            console.log(
                "❌ No TOKEN_ADDRESS provided and Token Details are incomplete, Asset Deployment cancelled.\n"
            );
            return;
        }
        console.log(
            "🪙  No TOKEN_ADDRESS provided — deploying a new collateral token (dev/testnet only; real collateral assets should be provided via TOKEN_ADDRESS)."
        );
        const tokenDeploymentResult = await deployer.deployContract(
            getStblTokenContractConfig(
                basePath,
                deployerAddress,
                tokenName,
                tokenSymbol,
                Number(tokenDecimals)
            ),
            true
        );
        tokenAddress = tokenDeploymentResult.contractAddress;
    }

    let ORACLE_PRICE_DECIMALS: string = process.env.ORACLE_PRICE_DECIMALS || "9";
    let ORACLE_PRICE_THRESHOLD: string = process.env.ORACLE_PRICE_THRESHOLD || "2592000";
    let ASSET_PRICE: string = process.env.ASSET_PRICE || "1000000000";

    // ------------------------------------------------------------------
    // Resolve the upstream RWA price feed (USDY Oracle) address
    // ------------------------------------------------------------------
    // If an oracle has already been deployed for this RWA — e.g. it backs
    // another asset tracking the same underlying price feed — set
    // ORACLE_ADDRESS to reuse it instead of deploying a brand-new
    // UsdyOracle for every single asset.
    let providedOracleAddress: string = process.env.ORACLE_ADDRESS || "";
    let rwaOracleAddress: string;
    if (providedOracleAddress !== "") {
        console.log(
            "♻️  ORACLE_ADDRESS provided — reusing existing oracle:",
            providedOracleAddress
        );
        rwaOracleAddress = providedOracleAddress;
    } else {
        let USDY_MAX_DEVIATION_BPS: string = process.env.USDY_MAX_DEVIATION_BPS || "500";
        let USDY_MAX_AGE_SECONDS: string = process.env.USDY_MAX_AGE_SECONDS || "604800";
        console.log("🔮 No ORACLE_ADDRESS provided — deploying a new USDY Oracle.");
        const usdyOracleDeploymentResult = await deployer.deployContract(
            getUsdyOracleContractConfig(
                basePath,
                deployerAddress,
                assetId,
                tokenAddress,
                Number(ASSET_PRICE),
                Number(USDY_MAX_DEVIATION_BPS),
                Number(USDY_MAX_AGE_SECONDS),
                Number(ORACLE_PRICE_DECIMALS)
            ),
            true
        );
        rwaOracleAddress = usdyOracleDeploymentResult.contractAddress;
    }

    // Sanity check before paying for an Asset Oracle deployment: AssetOracle's
    // constructor hard-fails if price_decimals doesn't match the upstream
    // feed's own decimals() — surface that mismatch clearly up front,
    // especially relevant when ORACLE_ADDRESS points at a previously
    // deployed/reused oracle with different decimals than this run expects.
    let upstreamDecimals = await deployer.readContract(rwaOracleAddress, "decimals", []);
    if (Number(upstreamDecimals) !== Number(ORACLE_PRICE_DECIMALS)) {
        console.log(
            `❌ ORACLE_PRICE_DECIMALS (${ORACLE_PRICE_DECIMALS}) does not match the upstream oracle's decimals() (${upstreamDecimals}). Asset Deployment cancelled.\n`
        );
        return;
    }

    // Deploy Asset Oracle Contract (per-asset adapter that AssetIssuer reads from)
    const assetOracleDeploymentResult = await deployer.deployContract(
        getOracleContractConfig(
            basePath,
            deployerAddress,
            assetId,
            rwaOracleAddress,
            Number(ORACLE_PRICE_DECIMALS),
            Number(ORACLE_PRICE_THRESHOLD)
        ),
        true
    );

    // Wire the Asset Oracle to the collateral asset it should quote a price
    // for. This is required before AssetIssuer can call fetch_price() —
    // skipping it bricks deposit/withdraw/yield-distribution for this asset
    // (fails safe/atomic, but the asset is unusable until fixed). Safe to
    // call even if the Asset Oracle was reused from a prior run.
    {
        let constructorArgs: xdr.ScVal[] = [];
        constructorArgs.push(nativeToScVal(deployerAddress, { type: "address" }));
        constructorArgs.push(nativeToScVal(tokenAddress, { type: "address" }));
        await deployer.invokeContract(
            assetOracleDeploymentResult.contractAddress,
            "setup_asset",
            constructorArgs
        );
    }

    // Deploy Asset Issuer Contract
    const assetIssuerDeploymentResult = await deployer.deployContract(
        getIssuerContractConfig(
            basePath,
            deployerAddress,
            Number(contractType),
            registerAddress,
            assetId
        ),
        true
    );

    // Deploy Asset YD Contract
    const yieldDistributorDeploymentResult = await deployer.deployContract(
        getYieldDistributorContractConfig(basePath, deployerAddress, registerAddress, assetId),
        true
    );

    let DEPOSIT_FEE: string = process.env.DEPOSIT_FEE || "0";
    let WITHDRAW_FEE: string = process.env.WITHDRAW_FEE || "0";
    let INSURANCE_FEE: string = process.env.INSURANCE_FEE || "0";
    let YIELD_FEE: string = process.env.YIELD_FEE || "0";

    let HAIR_CUT: string = process.env.HAIR_CUT || "0";
    let LIMIT: string = process.env.LIMIT || "";
    let DURATION: string = process.env.DURATION || "";
    let YIELD_DURATION: string = process.env.YIELD_DURATION || "";

    {
        let constructorArgs: xdr.ScVal[] = [];
        constructorArgs.push(nativeToScVal(deployerAddress, { type: "address" }));
        constructorArgs.push(nativeToScVal(assetId, { type: "u64" }));
        let addresses: xdr.ScVal[] = [
            nativeToScVal(tokenAddress, { type: "address" }),
            nativeToScVal(assetIssuerDeploymentResult.contractAddress, { type: "address" }),
            nativeToScVal(yieldDistributorDeploymentResult.contractAddress, { type: "address" }),
            nativeToScVal(assetOracleDeploymentResult.contractAddress, { type: "address" }),
        ];
        let addressArray = xdr.ScVal.scvVec(addresses);
        // constructorArgs.push(nativeToScVal(addresses, { type: "vec" }));
        constructorArgs.push(addressArray);
        constructorArgs.push(nativeToScVal(HAIR_CUT, { type: "u128" }));
        constructorArgs.push(nativeToScVal(LIMIT, { type: "u128" }));
        let fees: xdr.ScVal[] = [
            nativeToScVal(DEPOSIT_FEE, { type: "u128" }),
            nativeToScVal(WITHDRAW_FEE, { type: "u128" }),
            nativeToScVal(YIELD_FEE, { type: "u128" }),
            nativeToScVal(INSURANCE_FEE, { type: "u128" }),
            // registerAddress, registerAddress, registerAddress, registerAddress
        ];
        let feeArray = xdr.ScVal.scvVec(fees);
        // let fees = [DEPOSIT_FEE, WITHDRAW_FEE, YIELD_FEE, INSURANCE_FEE];
        constructorArgs.push(feeArray);
        // constructorArgs.push(nativeToScVal(fees, { type: "vec"}));
        constructorArgs.push(nativeToScVal(DURATION, { type: "u64" }));
        constructorArgs.push(nativeToScVal(YIELD_DURATION, { type: "u64" }));
        constructorArgs.push(nativeToScVal(Buffer.from([]), { type: "bytes" }));

        await deployer.invokeContract(registerAddress, "setup_asset", constructorArgs);
    }
}

// ============================================================================
// RUN
// ============================================================================

if (require.main === module) {
    const { Command, Option } = require("commander");
    const program = new Command();
    program
        .name("asset-deployer")
        .description("Register and deploy all contracts for a new collateral asset")
        .requiredOption("-b, --base-path <path>", "Directory containing compiled .wasm files")
        .requiredOption("--asset-name <name>", "Human-readable asset name")
        .requiredOption("--asset-description <desc>", "Asset description")
        .requiredOption("--asset-type <type>", "Asset type (u32)")
        .requiredOption("--contract-type <type>", "Contract type: LT=1, PT=2, DLT=3, DPT=4")
        .option("--asset-id <id>", "Reuse an existing asset ID instead of registering a new one")
        .option(
            "--token-address <addr>",
            "Existing collateral token address (skip token deployment)"
        )
        .option("--token-name <name>", "Token name (only if deploying a new token)")
        .option("--token-symbol <sym>", "Token symbol (only if deploying a new token)")
        .option("--token-decimals <n>", "Token decimals (only if deploying a new token)")
        .option(
            "--oracle-address <addr>",
            "Reuse an existing RWA oracle instead of deploying a new one"
        )
        .option(
            "--oracle-price-decimals <n>",
            "Oracle price decimals (must match upstream oracle)",
            "9"
        )
        .option(
            "--oracle-price-threshold <n>",
            "Max price age in seconds before Asset Oracle reports stale",
            "2592000"
        )
        .option(
            "--asset-price <n>",
            "Initial oracle price in base units (only for fresh USDY Oracle)",
            "1000000000"
        )
        .option(
            "--usdy-max-deviation-bps <n>",
            "Max price deviation in bps (only for fresh USDY Oracle)",
            "500"
        )
        .option(
            "--usdy-max-age-seconds <n>",
            "Max price age in seconds (only for fresh USDY Oracle)",
            "604800"
        )
        .option("--deposit-fee <n>", "Deposit fee (u128)", "0")
        .option("--withdraw-fee <n>", "Withdraw fee (u128)", "0")
        .option("--insurance-fee <n>", "Insurance fee (u128)", "0")
        .option("--yield-fee <n>", "Yield fee (u128)", "0")
        .option("--hair-cut <n>", "Haircut (u128)", "0")
        .option("--limit <n>", "Max total deposit cap (u128)", "0")
        .option("--duration <n>", "Asset lock duration in seconds (u64)", "0")
        .option("--yield-duration <n>", "Minimum hold before yield claim in seconds (u64)", "0")
        .addHelpText(
            "after",
            `
What it does:
  1. Registers the asset in Register (or reuses --asset-id)
  2. Resolves collateral token (--token-address or deploys a new one)
  3. Resolves RWA oracle (--oracle-address or deploys a new USDY Oracle)
  4. Deploys Asset Oracle adapter and calls setup_asset on it
  5. Deploys Asset Issuer
  6. Deploys Asset Yield Distributor
  7. Calls setup_asset on Register to wire everything together

Notes:
  In production always provide --token-address (the real collateral token already exists on-chain).
  Omit --token-address only on testnet when deploying a throwaway token.
  If two assets share the same price feed, pass --oracle-address to reuse the existing USDY Oracle.

Env:
  SOURCE_SECRET, NETWORK, TAG, DEPLOYMENT_FILE_PATH

Examples:
  # Production
  NETWORK=mainnet TAG=mainnet bun run src/deploy/asset_deployer.ts \\
    -b ../target/wasm32v1-none/release \\
    --asset-name USDY --asset-description "Ondo U.S. Dollar Yield" \\
    --asset-type 1 --contract-type 1 \\
    --token-address CD2HWOV... --oracle-address CAFLYLG...

  # Testnet with fresh token
  NETWORK=testnet TAG=indexing1 bun run src/deploy/asset_deployer.ts \\
    -b ../target/wasm32v1-none/release \\
    --asset-name USDY --asset-description "Ondo U.S. Dollar Yield" \\
    --asset-type 1 --contract-type 1 \\
    --token-name USDY --token-symbol USDY --token-decimals 6`
        );
    program.parse(process.argv);
    const o = program.opts() as Record<string, string>;
    process.env.BASE_PATH = o.basePath;
    process.env.ASSET_NAME = o.assetName;
    process.env.ASSET_DESCRIPTION = o.assetDescription;
    process.env.ASSET_TYPE = o.assetType;
    process.env.CONTRACT_TYPE = o.contractType;
    if (o.assetId) process.env.ASSET_ID = o.assetId;
    if (o.tokenAddress) process.env.TOKEN_ADDRESS = o.tokenAddress;
    if (o.tokenName) process.env.TOKEN_NAME = o.tokenName;
    if (o.tokenSymbol) process.env.TOKEN_SYMBOL = o.tokenSymbol;
    if (o.tokenDecimals) process.env.TOKEN_DECIMALS = o.tokenDecimals;
    if (o.oracleAddress) process.env.ORACLE_ADDRESS = o.oracleAddress;
    process.env.ORACLE_PRICE_DECIMALS = o.oraclePriceDecimals ?? "9";
    process.env.ORACLE_PRICE_THRESHOLD = o.oraclePriceThreshold ?? "2592000";
    process.env.ASSET_PRICE = o.assetPrice ?? "1000000000";
    process.env.USDY_MAX_DEVIATION_BPS = o.usdyMaxDeviationBps ?? "500";
    process.env.USDY_MAX_AGE_SECONDS = o.usdyMaxAgeSeconds ?? "604800";
    process.env.DEPOSIT_FEE = o.depositFee ?? "0";
    process.env.WITHDRAW_FEE = o.withdrawFee ?? "0";
    process.env.INSURANCE_FEE = o.insuranceFee ?? "0";
    process.env.YIELD_FEE = o.yieldFee ?? "0";
    process.env.HAIR_CUT = o.hairCut ?? "0";
    process.env.LIMIT = o.limit ?? "0";
    process.env.DURATION = o.duration ?? "0";
    process.env.YIELD_DURATION = o.yieldDuration ?? "0";
    main().catch((error) => {
        console.error("Fatal error:", error);
        process.exit(1);
    });
}
