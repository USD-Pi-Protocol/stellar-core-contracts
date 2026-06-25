import { Keypair, nativeToScVal, xdr } from "@stellar/stellar-sdk";
import dotenv from "dotenv";
import { MultiContractDeployer } from "../deploy/multi-contract-deploy";
import { DeploymentConfig } from "../deploy/contracts.configs";
import { DeploymentManager } from "../deployment-manager";

import { ContractValidator } from "./validation-report";

// ============================================================================
// MAIN VALIDATION SCRIPT
// ============================================================================

async function main() {
    dotenv.config();

    console.log("=".repeat(80));
    console.log("🔍 Asset SETUP VALIDATION");
    console.log("=".repeat(80) + "\n");

    // Configuration
    let network: string = process.env.NETWORK || "";
    if (network !== "testnet" && network !== "mainnet") {
        throw new Error("Please provide correct NETWORK environment variable");
    }

    let tag: string = process.env.TAG || "testing";

    const config: DeploymentConfig = {
        network: network,
        deployerSecretKey: process.env.SOURCE_SECRET || "YOUR_SECRET_KEY",
        tag: tag,
        deploymentsFilePath: process.env.DEPLOYMENT_FILE_PATH || "./deployments.json",
    };

    if (config.deployerSecretKey === "YOUR_SECRET_KEY") {
        throw new Error("Please set SOURCE_SECRET environment variable");
    }

    // Get deployer address
    // const deployerAddress = Keypair.fromSecret(config.deployerSecretKey).publicKey();
    const deployerAddress = "GDYR5F3NCGBDAKN2HRLJFWE5IQ7H56HKSMP2ZKGNMWRPDNKZ5TTN2HXW";

    // Initialize validator
    const validator = new ContractValidator(config);
    const multiContractDeployer = new MultiContractDeployer(config);

    // Load deployment addresses from deployment manager
    const deploymentManager = new DeploymentManager(
        config.deploymentsFilePath || "./deployments.json"
    );

    const registerDeployment = deploymentManager.getDeployment(tag, network, "RegisterContract");

    if (!registerDeployment) {
        throw new Error("Deployment addresses not found. Please run deployment script first.");
    }

    let assetId: number = Number(process.env.ASSET_ID) || 0;
    if (assetId == 0) {
        throw new Error("Please set ASSET_ID environment variable");
    }

    let args: xdr.ScVal[] = [nativeToScVal(assetId, { type: "u64" })];
    let assetData = await multiContractDeployer.readContract(
        registerDeployment.address,
        "fetch_asset_data",
        args
    );

    let issuerAddress: string = assetData.issuer;
    let oracleAddress: string = assetData.oracle;
    let yieldDisttributorAddress: string = assetData.reward_distributor;
    let tokenAddress: string = assetData.token;
    let rwaOracle: string = assetData.token;

    console.log("📂 Loaded Deployment Addresses:");
    console.log(`  Issuer Token: ${issuerAddress}`);
    console.log(`  Oracle Token: ${oracleAddress}`);
    console.log(`  Yield Distributor: ${yieldDisttributorAddress}`);
    console.log(`  Token: ${tokenAddress}\n`);

    // ========================================
    // QUERYING 1: Issuer Contract Configuration Integrity
    // ========================================
    console.log("\n" + "=".repeat(80));
    console.log("📋 SECTION 1: Reading Issuer Contract Configurations");
    console.log("=".repeat(80));

    await multiContractDeployer.readWasmCode(issuerAddress);
    {
        await multiContractDeployer.readContract(
            issuerAddress,
            "version",
            []
        );
    }
    {
        await multiContractDeployer.readContract(
            issuerAddress,
            "fetch_asset_id",
            []
        );
    }
    {
        await multiContractDeployer.readContract(
            issuerAddress,
            "fetch_registry",
            []
        );
    }
    {
        await multiContractDeployer.readContract(
            issuerAddress,
            "fetch_vault_data",
            []
        );
    }

    // ========================================
    // QUERYING 2: YLD Contract Configuration Integrity
    // ========================================
    console.log("\n" + "=".repeat(80));
    console.log("👤 SECTION 2: Reading Asset Oracle Contract Configurations");
    console.log("=".repeat(80));

    await multiContractDeployer.readWasmCode(oracleAddress);
    {
        await multiContractDeployer.readContract(
            oracleAddress,
            "version",
            []
        );
    }
    {
        await multiContractDeployer.readContract(
            oracleAddress,
            "fetch_price_threshold",
            []
        );
    }
    {
        await multiContractDeployer.readContract(
            oracleAddress,
            "fetch_price",
            []
        );
    }
    {
        await multiContractDeployer.readContract(
            oracleAddress,
            "is_enabled",
            []
        );
    }
    {
        await multiContractDeployer.readContract(
            oracleAddress,
            "get_cached_price",
            []
        );
    }
    {
        rwaOracle = await multiContractDeployer.readContract(
            oracleAddress,
            "get_rwa_oracle",
            []
        );
    }
    if (rwaOracle == tokenAddress) {
        throw new Error("Some Error in Fetching Correct RWA Oracle Address.");
    }

    // ========================================
    // QUERYING 3: RWA Oracle Contract Configuration Integrity
    // ========================================
    console.log("\n" + "=".repeat(80));
    console.log("🪙 SECTION 3: Quering RWA Oracle Contract Configuration");
    console.log("=".repeat(80));

    await multiContractDeployer.readWasmCode(rwaOracle);
    {
        await multiContractDeployer.readContract(
            rwaOracle,
            "assets",
            []
        );
    }
    {
        await multiContractDeployer.readContract(
            rwaOracle,
            "base",
            []
        );
    }
    {
        await multiContractDeployer.readContract(
            rwaOracle,
            "decimals",
            []
        );
    }
    {
        await multiContractDeployer.readContract(
            rwaOracle,
            "is_paused",
            []
        );
    }
    {

        await multiContractDeployer.readContract(
            rwaOracle,
            "lastprice",
            [makeAssetStellar(tokenAddress)]
        );
    }

    // ========================================
    // QUERYING 4: Yield Distributor Contract Configuration Integrity
    // ========================================
    console.log("\n" + "=".repeat(80));
    console.log("🪙 SECTION 4: Quering Yield Distributor Contract Configuration");
    console.log("=".repeat(80));

    await multiContractDeployer.readWasmCode(yieldDisttributorAddress);
    {
        await multiContractDeployer.readContract(
            yieldDisttributorAddress,
            "version",
            []
        );
    }
    {
        await multiContractDeployer.readContract(
            yieldDisttributorAddress,
            "fetch_asset_id",
            []
        );
    }
    {
        await multiContractDeployer.readContract(
            yieldDisttributorAddress,
            "fetch_previous_distribution",
            []
        );
    }
    {
        await multiContractDeployer.readContract(
            yieldDisttributorAddress,
            "fetch_total_supply",
            []
        );
    }

    // ========================================
    // QUERYING 5: Asset Token Contract Configuration Integrity
    // ========================================
    console.log("\n" + "=".repeat(80));
    console.log("🪙 SECTION 5: Quering Asset Token Contract Configuration");
    console.log("=".repeat(80));

    await multiContractDeployer.readWasmCode(tokenAddress);
    {
        await multiContractDeployer.readContract(
            tokenAddress,
            "name",
            []
        );
    }
    {
        await multiContractDeployer.readContract(
            tokenAddress,
            "symbol",
            []
        );
    }
    {
        await multiContractDeployer.readContract(
            tokenAddress,
            "decimals",
            []
        );
    }
}

function makeAssetStellar(address: string): xdr.ScVal {
    return xdr.ScVal.scvVec([
        xdr.ScVal.scvSymbol("Stellar"), // enum variant name
        nativeToScVal(address, { type: "address" }), // inner Address value
    ]);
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
