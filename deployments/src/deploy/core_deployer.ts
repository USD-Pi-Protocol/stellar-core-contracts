import { nativeToScVal, xdr } from "@stellar/stellar-sdk";
import dotenv from "dotenv";
import { MultiContractDeployer } from "./multi-contract-deploy";
import {
    DeploymentConfig,
    getCoreContractConfig,
    getRegisterContractConfig,
    getUsstContractConfig,
    getYldContractConfig,
} from "./contracts.configs";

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
    await deployer.init();

    // Get deployer address for initialization
    const deployerAddress = deployer.getPublicAddress();

    // ========================================
    // OPTION 1: Deploy contracts one by one
    // ========================================
    console.log("🎯 Deployment Strategy: One by one\n");

    // Deploy Usst Token Contract
    const usstDeploymentResult = await deployer.deployContract(
        getUsstContractConfig(basePath, deployerAddress),
        true // skip confirmation
    );

    // Deploy Yld Token Contract
    let baseURI: string = process.env.YLD_BASE_URI || "";
    const yldDeploymentResult = await deployer.deployContract(
        getYldContractConfig(basePath, deployerAddress, baseURI),
        true // skip confirmation
    );

    // Deploy Register Contract (uses token address from previous deployment)
    const registerDeploymentResult = await deployer.deployContract(
        getRegisterContractConfig(
            basePath,
            deployerAddress,
            yldDeploymentResult.contractAddress,
            usstDeploymentResult.contractAddress
        ),
        true
    );

    // Deploy Governance Contract
    const coreDeploymentResult = await deployer.deployContract(
        getCoreContractConfig(basePath, deployerAddress, registerDeploymentResult.contractAddress),
        true
    );

    {
        let constructorArgs: xdr.ScVal[] = [];
        constructorArgs.push(nativeToScVal(deployerAddress, { type: "address" }));
        constructorArgs.push(
            nativeToScVal(coreDeploymentResult.contractAddress, { type: "address" })
        );
        await deployer.invokeContract(
            registerDeploymentResult.contractAddress,
            "set_core",
            constructorArgs
        );
    }
    {
        let constructorArgs: xdr.ScVal[] = [];
        constructorArgs.push(nativeToScVal(deployerAddress, { type: "address" }));
        constructorArgs.push(nativeToScVal(deployerAddress, { type: "address" }));
        await deployer.invokeContract(
            registerDeploymentResult.contractAddress,
            "set_treasury",
            constructorArgs
        );
    }

    {
        let constructorArgs: xdr.ScVal[] = [];
        constructorArgs.push(nativeToScVal(deployerAddress, { type: "address" }));
        constructorArgs.push(
            nativeToScVal(coreDeploymentResult.contractAddress, { type: "address" })
        );
        constructorArgs.push(nativeToScVal("MINTER_ROLE", { type: "string" }));
        await deployer.invokeContract(
            usstDeploymentResult.contractAddress,
            "grant_role",
            constructorArgs
        );
    }
    {
        let constructorArgs: xdr.ScVal[] = [];
        constructorArgs.push(nativeToScVal(deployerAddress, { type: "address" }));
        constructorArgs.push(
            nativeToScVal(coreDeploymentResult.contractAddress, { type: "address" })
        );
        constructorArgs.push(nativeToScVal("MINTER_ROLE", { type: "string" }));
        await deployer.invokeContract(
            yldDeploymentResult.contractAddress,
            "grant_role",
            constructorArgs
        );
    }
}

// ============================================================================
// RUN
// ============================================================================

if (require.main === module) {
    const { Command } = require("commander");
    const program = new Command();
    program
        .name("core-deployer")
        .description("Deploy USST, YLD, Register, and Core contracts and wire them together")
        .requiredOption("-b, --base-path <path>", "Directory containing compiled .wasm files")
        .option("--yld-base-uri <uri>", "Base URI for YLD NFT metadata", "")
        .addHelpText(
            "after",
            `
What it does:
  1. Deploys USST Token
  2. Deploys YLD Token
  3. Deploys Register Contract (links USST + YLD)
  4. Deploys Core Contract (links to Register)
  5. Calls set_core and set_treasury on Register
  6. Grants MINTER_ROLE to Core on USST and YLD

Notes:
  Treasury is initially set to the deployer address.
  Transfer treasury to a multisig after validation.

Env:
  SOURCE_SECRET, NETWORK, TAG, DEPLOYMENT_FILE_PATH

Examples:
  NETWORK=testnet TAG=indexing1 bun run src/deploy/core_deployer.ts -b ../target/wasm32v1-none/release`
        );
    program.parse(process.argv);
    const opts = program.opts() as { basePath: string; yldBaseUri: string };
    process.env.BASE_PATH = opts.basePath;
    process.env.YLD_BASE_URI = opts.yldBaseUri;
    main().catch((error) => {
        console.error("Fatal error:", error);
        process.exit(1);
    });
}
