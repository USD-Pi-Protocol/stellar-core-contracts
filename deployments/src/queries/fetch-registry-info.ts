import { nativeToScVal } from "@stellar/stellar-sdk";
import dotenv from "dotenv";
import { MultiContractDeployer } from "../deploy/multi-contract-deploy";
import { DeploymentConfig } from "../deploy/contracts.configs";

// ============================================================================
// MAIN Execution / Configuration / Query SCRIPT
// ============================================================================

async function main() {
    dotenv.config();

    let network: string = process.env.NETWORK || "";
    if (network != "testnet" && network != "mainnet") {
        throw new Error("Please provide correct NETWORK environment variable");
    }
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
    const multiContractDeployer = new MultiContractDeployer(config);

    let registerDeployment = multiContractDeployer.deploymentManager.getDeployment(
        tag,
        network,
        "RegisterContract"
    );
    if (registerDeployment === null) {
        console.log("❌ Register Deployment is not present, Please check Details.\n");
        return;
    }
    let registerAddress: string = registerDeployment?.address;
    console.log("=".repeat(80) + "\n");
    console.log("Registry Contract Information");

    let assetCounter: number = await multiContractDeployer.readContract(
        registerAddress,
        "fetch_counter",
        []
    );
    console.log(`AssetCounter => ${assetCounter}`);

    let yld: string = await multiContractDeployer.readContract(
        registerAddress,
        "fetch_yld_token",
        []
    );
    console.log(`YLD => ${yld}`);

    let usst: string = await multiContractDeployer.readContract(
        registerDeployment.address,
        "fetch_usst_token",
        []
    );
    console.log(`USST => ${usst}`);

    let core: string = await multiContractDeployer.readContract(
        registerDeployment.address,
        "fetch_core",
        []
    );
    console.log(`CORE => ${core}`);

    let treasury: string = await multiContractDeployer.readContract(
        registerDeployment.address,
        "fetch_treasury",
        []
    );
    console.log(`Treasury => ${treasury}`);

    let version: string = await multiContractDeployer.readContract(
        registerDeployment.address,
        "get_contract_version",
        []
    );
    console.log(`Version => ${version}`);

    for (let index = 1; index <= assetCounter; index++) {
        await multiContractDeployer.readContract(registerAddress, "fetch_asset_data", [
            nativeToScVal(index, { type: "u64" }),
        ]);
    }
    console.log("=".repeat(80) + "\n");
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
