import { Keypair, nativeToScVal, xdr } from "@stellar/stellar-sdk";
import dotenv from "dotenv";
import { MultiContractDeployer } from "../deploy/multi-contract-deploy";
import {
    DeploymentConfig,
    getCoreContractConfig,
    getRegisterContractConfig,
    getUpgraderContractConfig,
    getUsstContractConfig,
    getYldContractConfig,
} from "../deploy/contracts.configs";

// ============================================================================
// MAIN DEPLOYMENT SCRIPT => Core Deployment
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

    // Get deployer address for initialization
    const deployerAddress = Keypair.fromSecret(config.deployerSecretKey).publicKey();

    // ========================================
    // OPTION 1: Deploy contracts one by one
    // ========================================
    console.log("🎯 Deployment Strategy: One by one\n");

    // Deploy Upgrader Contract
    const upgraderDeploymentResult = await deployer.deployContract(
        getUpgraderContractConfig(basePath, deployerAddress),
        true // skip confirmation
    );

    let registerContract = deployer.deploymentManager.getDeployment(
        deployer.tag,
        deployer.network,
        "RegisterContract"
    );
    if (registerContract === null) {
        console.log("❌ Register Deployment is not present, Asset Deployment cancelled.\n");
        return;
    }
    {
        let constructorArgs: xdr.ScVal[] = [];
        constructorArgs.push(nativeToScVal(deployerAddress, { type: "address" }));
        constructorArgs.push(
            nativeToScVal(upgraderDeploymentResult.contractAddress, { type: "address" })
        );
        constructorArgs.push(nativeToScVal("UPGRADER_ROLE", { type: "string" }));
        await deployer.invokeContract(registerContract.address, "grant_role", constructorArgs);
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
