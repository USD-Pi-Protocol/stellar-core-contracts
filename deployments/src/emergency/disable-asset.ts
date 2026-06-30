import { nativeToScVal } from "@stellar/stellar-sdk";
import dotenv from "dotenv";
import { MultiContractDeployer } from "../deploy/multi-contract-deploy";
import { DeploymentConfig } from "../deploy/contracts.configs";

// ============================================================================
// EMERGENCY — Disable / Enable Asset
//
// Disabling an asset blocks new deposits while keeping existing positions intact.
// The asset can be re-enabled once the issue is resolved.
//
// Required env:
//   ACTION_NAME   — "disable_asset" or "enable_asset"
//   ASSET_ID      — the numeric asset ID to act on
//   NETWORK, TAG, SOURCE_SECRET
//
// Requires REGISTER_ROLE on the caller account.
// ============================================================================

async function disableAsset(
    deployer: MultiContractDeployer,
    registerAddress: string,
    callerAddress: string,
    assetId: number
): Promise<void> {
    console.log(`\n🔴 Disabling asset ID ${assetId}...`);
    await deployer.invokeContract(registerAddress, "disable_asset", [
        nativeToScVal(callerAddress, { type: "address" }),
        nativeToScVal(assetId, { type: "u64" }),
    ]);
    console.log(`✅ Asset ${assetId} disabled. New deposits are blocked.\n`);
}

async function enableAsset(
    deployer: MultiContractDeployer,
    registerAddress: string,
    callerAddress: string,
    assetId: number
): Promise<void> {
    console.log(`\n🟢 Enabling asset ID ${assetId}...`);
    await deployer.invokeContract(registerAddress, "enable_asset", [
        nativeToScVal(callerAddress, { type: "address" }),
        nativeToScVal(assetId, { type: "u64" }),
    ]);
    console.log(`✅ Asset ${assetId} enabled. Deposits are open.\n`);
}

// ============================================================================
// MAIN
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

    const action = process.env.ACTION_NAME || "";
    if (action !== "disable_asset" && action !== "enable_asset") {
        throw new Error('ACTION_NAME must be "disable_asset" or "enable_asset"');
    }

    const assetId = Number(process.env.ASSET_ID || "0");
    if (!assetId || assetId <= 0) {
        throw new Error("Please set a valid ASSET_ID environment variable");
    }

    const deployer = new MultiContractDeployer(config);
    await deployer.init();
    const callerAddress = deployer.getPublicAddress();

    // Resolve Register contract
    const registerInfo = deployer.deploymentManager.getDeployment(
        deployer.tag,
        deployer.network,
        "RegisterContract"
    );
    if (registerInfo === null) {
        console.log("❌ RegisterContract not found in deployments. Aborting.\n");
        return;
    }
    const registerAddress = registerInfo.address;

    // Fetch and display current asset state before acting
    const assetData = await deployer.readContract(registerAddress, "fetch_asset_data", [
        nativeToScVal(assetId, { type: "u64" }),
    ]);
    if (assetData === null) {
        console.log(`❌ Asset ID ${assetId} not found in Register. Aborting.\n`);
        return;
    }

    console.log(`\n⚠️  Asset ID      : ${assetId}`);
    console.log(`   Current status : ${JSON.stringify(assetData.status)}`);
    console.log(`   Action         : ${action}`);
    console.log(`   Caller         : ${callerAddress}`);
    console.log(`   Register       : ${registerAddress}`);
    console.log(`   Network        : ${network}  |  Tag : ${tag}`);

    const confirmed = await deployer.deploymentManager.promptConfirmation(
        `Confirm ${action} on asset ${assetId}?`
    );
    if (!confirmed) {
        console.log(`❌ ${action} cancelled.\n`);
        return;
    }

    if (action === "disable_asset") {
        await disableAsset(deployer, registerAddress, callerAddress, assetId);
    } else {
        await enableAsset(deployer, registerAddress, callerAddress, assetId);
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
