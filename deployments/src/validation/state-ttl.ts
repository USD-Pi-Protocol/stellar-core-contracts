import { Keypair, nativeToScVal, xdr } from "@stellar/stellar-sdk";
import dotenv from "dotenv";
import { MultiContractDeployer } from "../deploy/multi-contract-deploy";
import { DeploymentConfig } from "../deploy/contracts.configs";
import { DeploymentManager } from "../deployment-manager";

import { ContractValidator, ValidationResult, ValidationReport } from "./validation-report";

// ============================================================================
// MAIN VALIDATION SCRIPT
// ============================================================================

async function main() {
    dotenv.config();

    console.log("=".repeat(80));
    console.log("🔍 CORE SETUP State TTL Extend");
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
    const deployerAddress = Keypair.fromSecret(config.deployerSecretKey).publicKey();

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
    // VALIDATION 1: Register Contract Configuration Integrity
    // ========================================
    console.log("\n" + "=".repeat(80));
    console.log("📋 SECTION 1: Register Contract Configuration Integrity");
    console.log("=".repeat(80));

    {
        await multiContractDeployer.invokeContract(
            registerDeployment.address,
            "fetch_yld_token",
            []
        );
        let address: string = await multiContractDeployer.readContract(
            registerDeployment.address,
            "fetch_yld_token",
            []
        );
        validator.addResult(
            "YLD Address",
            "RegisterContract",
            yldDeployment.address,
            address,
            address == yldDeployment.address
        );
    }
    {
        await multiContractDeployer.invokeContract(
            registerDeployment.address,
            "fetch_usst_token",
            []
        );
        let address: string = await multiContractDeployer.readContract(
            registerDeployment.address,
            "fetch_usst_token",
            []
        );
        validator.addResult(
            "USST Address",
            "RegisterContract",
            usstDeployment.address,
            address,
            address == usstDeployment.address
        );
    }
    {
        let address: string = await multiContractDeployer.readContract(
            registerDeployment.address,
            "fetch_core",
            []
        );
        validator.addResult(
            "Core Address",
            "RegisterContract",
            coreDeployment.address,
            address,
            address == coreDeployment.address
        );
    }
    {
        let address: string = await multiContractDeployer.readContract(
            registerDeployment.address,
            "fetch_treasury",
            []
        );
        validator.addResult(
            "Treasury Address",
            "RegisterContract",
            deployerAddress,
            address,
            address == deployerAddress
        );
    }
    {
        let counterResponse: string = await multiContractDeployer.readContract(
            registerDeployment.address,
            "fetch_counter",
            []
        );

        let counter: number = Number(counterResponse);
        console.log("Asset Counter", counter);
        for (let index = 1; index <= counter; index++) {
            console.log("Asset Counter Index", index);
            let args: xdr.ScVal[] = [nativeToScVal(index, { type: "u64" })];
            await multiContractDeployer.invokeContract(
                registerDeployment.address,
                "fetch_asset_data",
                args
            );
            await multiContractDeployer.invokeContract(
                registerDeployment.address,
                "fetch_deposits",
                args
            );

            let assetData = await multiContractDeployer.readContract(
                registerDeployment.address,
                "fetch_asset_data",
                args
            );

            let issuerAddress = assetData.issuer;
            let oracleAddress = assetData.oracle;
            let yieldDisttributorAddress = assetData.reward_distributor;

            // All Instance Data
            await multiContractDeployer.invokeContract(issuerAddress, "fetch_asset_id", []);
            // All Instance Data
            await multiContractDeployer.invokeContract(oracleAddress, "fetch_price_threshold", []);
            // All Instance Data except Staking Data which is persistent against NFT ID
            await multiContractDeployer.invokeContract(
                yieldDisttributorAddress,
                "fetch_asset_id",
                []
            );
        }
    }

    // ========================================
    // VALIDATION 2: Core Address Configuration
    // ========================================
    console.log("\n" + "=".repeat(80));
    console.log("👤 SECTION 2: Core Address Configuration");
    console.log("=".repeat(80));

    {
        await multiContractDeployer.invokeContract(coreDeployment.address, "fetch_yld_token", []);
        let address: string = await multiContractDeployer.readContract(
            coreDeployment.address,
            "fetch_yld_token",
            []
        );
        validator.addResult(
            "YLD Address",
            "CoreContract",
            yldDeployment.address,
            address,
            address == yldDeployment.address
        );
    }
    {
        let address: string = await multiContractDeployer.readContract(
            coreDeployment.address,
            "fetch_usst_token",
            []
        );
        validator.addResult(
            "USST Address",
            "CoreContract",
            usstDeployment.address,
            address,
            address == usstDeployment.address
        );
    }
    {
        let address: string = await multiContractDeployer.readContract(
            coreDeployment.address,
            "fetch_registry",
            []
        );
        validator.addResult(
            "Core Address",
            "CoreContract",
            registerDeployment.address,
            address,
            address == registerDeployment.address
        );
    }

    // ========================================
    // VALIDATION 3: Tokens Minter Access Validation
    // ========================================
    console.log("\n" + "=".repeat(80));
    console.log("🪙 SECTION 3: Tokens Minter Access Validation");
    console.log("=".repeat(80));

    let args: xdr.ScVal[] = [
        nativeToScVal(coreDeployment.address, { type: "address" }),
        nativeToScVal("MINTER_ROLE", { type: "string" }),
    ];
    {
        await multiContractDeployer.invokeContract(usstDeployment.address, "has_role", args);
        let hasRole: boolean = await multiContractDeployer.readContract(
            usstDeployment.address,
            "has_role",
            args
        );
        validator.addResult("Minting Access", "UsstContract", true, hasRole, hasRole);
    }
    {
        await multiContractDeployer.invokeContract(yldDeployment.address, "has_role", args);
        let hasRole: boolean = await multiContractDeployer.readContract(
            yldDeployment.address,
            "has_role",
            args
        );
        validator.addResult("Minting Access", "YldContract", true, hasRole, hasRole);
    }

    // ========================================
    // Generate and Display Report
    // ========================================
    const report = validator.generateReport();
    validator.printReport(report);
    // validator.saveReport(report, "./validation-report.json");

    // Exit with error code if any checks failed
    if (report.failed > 0) {
        console.log("\n⚠️  WARNING: Some validation checks failed!");
        console.log("Please review the failed checks and fix any issues.\n");
        process.exit(1);
    } else {
        console.log("\n✅ All validation checks passed!");
        console.log("Your core setup is properly configured.\n");
        process.exit(0);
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
