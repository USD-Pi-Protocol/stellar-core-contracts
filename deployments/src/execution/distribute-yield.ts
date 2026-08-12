import { nativeToScVal } from "@stellar/stellar-sdk";
import dotenv from "dotenv";
import { MultiContractDeployer } from "../deploy/multi-contract-deploy";
import { DeploymentConfig } from "../deploy/contracts.configs";

// ============================================================================
// EXECUTION — Distribute Yield
//
// Triggers yield distribution on the YieldDistributor contract for a given
// asset. The reward amount is read from the environment.
//
// Required env:
//   ASSET_ID       — asset to distribute yield for
//   REWARD_AMOUNT  — yield amount to distribute (u128, in token base units)
//   NETWORK, TAG, SOURCE_SECRET
//
// Requires YD_ROLE (YIELD_DISTRIBUTOR_ROLE) on the caller account.
// ============================================================================

async function main() {
    dotenv.config();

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

    const assetId = Number(process.env.ASSET_ID || "0");
    if (!assetId || assetId <= 0) {
        throw new Error("Please set a valid ASSET_ID environment variable");
    }

    const deployer = new MultiContractDeployer(config);
    await deployer.init();
    const callerAddress = deployer.getPublicAddress();

    // Resolve YieldDistributor contract for this asset
    const issuerName = `Issuer-${assetId}-Contract`;
    const issuerInfo = deployer.deploymentManager.getDeployment(
        deployer.tag,
        deployer.network,
        issuerName
    );
    if (issuerInfo === null) {
        console.log(`❌ ${issuerName} not found in deployments. Aborting.\n`);
        return;
    }
    const issuerAddress = issuerInfo.address;

    console.log(`\n📤 Distribute Yield`);
    console.log(`   Asset ID      : ${assetId}`);
    console.log(`   Issuer   : ${issuerAddress}`);
    console.log(`   Caller        : ${callerAddress}`);
    console.log(`   Network       : ${network}  |  Tag : ${tag}`);

    const confirmed = await deployer.deploymentManager.promptConfirmation(
        "Confirm distribute_reward call?"
    );
    if (!confirmed) {
        console.log("❌ Distribute yield cancelled.\n");
        return;
    }

    await deployer.invokeContract(issuerAddress, "distribute_yield", [
        nativeToScVal(callerAddress, { type: "address" }),
    ]);

    console.log(`\n✅ Yield distributed successfully for asset ${assetId}.`);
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
