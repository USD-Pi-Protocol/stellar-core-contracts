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
    main().catch((error) => {
        console.error("Fatal error:", error);
        process.exit(1);
    });
}
