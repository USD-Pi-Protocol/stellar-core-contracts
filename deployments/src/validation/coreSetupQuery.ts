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
    console.log("🔍 CORE SETUP VALIDATION");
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

    const usstDeployment = deploymentManager.getDeployment(tag, network, "UsstToken");
    const yldDeployment = deploymentManager.getDeployment(tag, network, "YldToken");
    const registerDeployment = deploymentManager.getDeployment(tag, network, "RegisterContract");
    const coreDeployment = deploymentManager.getDeployment(tag, network, "CoreContract");

    if (!usstDeployment || !yldDeployment || !registerDeployment || !coreDeployment) {
        throw new Error("Deployment addresses not found. Please run deployment script first.");
    }

    console.log("📂 Loaded Deployment Addresses:");
    console.log(`  USST Token: ${usstDeployment.address}`);
    console.log(`  YLD Token: ${yldDeployment.address}`);
    console.log(`  Register: ${registerDeployment.address}`);
    console.log(`  Core: ${coreDeployment.address}\n`);

    // ========================================
    // QUERYING 1: USST Contract Configuration Integrity
    // ========================================
    console.log("\n" + "=".repeat(80));
    console.log("📋 SECTION 1: Reading USST Contract Configurations");
    console.log("=".repeat(80));

    await multiContractDeployer.readWasmCode(usstDeployment.address);
    {
        await multiContractDeployer.readContract(
            usstDeployment.address,
            "version",
            []
        );
    }
    {
        await multiContractDeployer.readContract(
            usstDeployment.address,
            "name",
            []
        );
    }
    {
        await multiContractDeployer.readContract(
            usstDeployment.address,
            "decimals",
            []
        );
    }
    {
        await multiContractDeployer.readContract(
            usstDeployment.address,
            "symbol",
            []
        );
    }
    {
        await multiContractDeployer.readContract(
            usstDeployment.address,
            "is_paused",
            []
        );
    }

    // ========================================
    // QUERYING 2: YLD Contract Configuration Integrity
    // ========================================
    console.log("\n" + "=".repeat(80));
    console.log("👤 SECTION 2: Reading YLD Contract Configurations");
    console.log("=".repeat(80));

    await multiContractDeployer.readWasmCode(yldDeployment.address);
    {
        await multiContractDeployer.readContract(
            yldDeployment.address,
            "version",
            []
        );
    }
    {
        await multiContractDeployer.readContract(
            yldDeployment.address,
            "name",
            []
        );
    }
    {
        await multiContractDeployer.readContract(
            yldDeployment.address,
            "symbol",
            []
        );
    }
    {
        await multiContractDeployer.readContract(
            yldDeployment.address,
            "get_nft_counter",
            []
        );
    }
    {
        await multiContractDeployer.readContract(
            yldDeployment.address,
            "is_paused",
            []
        );
    }
    {
        await multiContractDeployer.readContract(
            yldDeployment.address,
            "get_token_url",
            [nativeToScVal("1", { type: "string"})]
        );
    }

    // ========================================
    // QUERYING 3: Register Contract Configuration Integrity
    // ========================================
    console.log("\n" + "=".repeat(80));
    console.log("🪙 SECTION 3: Quering Register Contract Configuration");
    console.log("=".repeat(80));

    await multiContractDeployer.readWasmCode(registerDeployment.address);
    {
        await multiContractDeployer.readContract(
            registerDeployment.address,
            "get_contract_version",
            []
        );
    }
    {
        await multiContractDeployer.readContract(
            registerDeployment.address,
            "fetch_core",
            []
        );
    }
    {
        await multiContractDeployer.readContract(
            registerDeployment.address,
            "fetch_counter",
            []
        );
    }
    {
        await multiContractDeployer.readContract(
            registerDeployment.address,
            "fetch_treasury",
            []
        );
    }
    {
        await multiContractDeployer.readContract(
            registerDeployment.address,
            "fetch_usst_token",
            []
        );
    }
    {
        await multiContractDeployer.readContract(
            registerDeployment.address,
            "fetch_yld_token",
            []
        );
    }

    // ========================================
    // QUERYING 3: Core Contract Configuration Integrity
    // ========================================
    console.log("\n" + "=".repeat(80));
    console.log("🪙 SECTION 3: Quering Core Contract Configuration");
    console.log("=".repeat(80));

    await multiContractDeployer.readWasmCode(coreDeployment.address);
    {
        await multiContractDeployer.readContract(
            coreDeployment.address,
            "version",
            []
        );
    }
    {
        await multiContractDeployer.readContract(
            coreDeployment.address,
            "fetch_registry",
            []
        );
    }
    {
        await multiContractDeployer.readContract(
            coreDeployment.address,
            "fetch_usst_token",
            []
        );
    }
    {
        await multiContractDeployer.readContract(
            coreDeployment.address,
            "fetch_yld_token",
            []
        );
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
