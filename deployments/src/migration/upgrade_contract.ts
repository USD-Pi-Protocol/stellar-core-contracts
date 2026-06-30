import { Keypair, nativeToScVal, xdr } from "@stellar/stellar-sdk";
import dotenv from "dotenv";
import { MultiContractDeployer } from "../deploy/multi-contract-deploy";
import { ContractConfig, DeploymentConfig } from "../deploy/contracts.configs";
import path from "path";

// ============================================================================
// MAIN DEPLOYMENT SCRIPT => Asset Deployment
// ============================================================================

async function main() {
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

    // Get deployer address for initialization
    const deployerAddress = Keypair.fromSecret(config.deployerSecretKey).publicKey();

    // ========================================
    // OPTION 1: Deploy contracts one by one
    // ========================================
    console.log("🎯 Contract Migration Strategy: One by one\n");

    let contractName: string = "RegisterContract";
    let wasmFilePath: string = path.join(basePath, "register.wasm");
    let contractConfig: ContractConfig = {
        name: contractName,
        wasmPath: wasmFilePath,
        initArgs: [],
    };
    // Deploy Mock RWA Oracle Contract
    await deployer.upgradeContractInstance(contractConfig, true);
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
