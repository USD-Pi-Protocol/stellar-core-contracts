import { nativeToScVal } from "@stellar/stellar-sdk";
import dotenv from "dotenv";
import { MultiContractDeployer } from "../deploy/multi-contract-deploy";
import { DeploymentConfig } from "../deploy/contracts.configs";

// ============================================================================
// EMERGENCY — Emergency Stop and Emergency Withdraw
//
// emergency_stop  : Marks the asset as EmergencyStop in the Register.
//                   Permanently blocks new deposits AND normal withdrawals.
//                   This state is IRREVERSIBLE — the asset cannot be re-enabled.
//
// emergency_withdraw : Drains remaining collateral from the Issuer vault to
//                      the treasury address. Called per token_id for each
//                      active position.
//
// Typical flow:
//   1. Run emergency_stop  (once, on the Register)
//   2. Run emergency_withdraw for each outstanding token_id
//
// Required env:
//   ACTION_NAME    — "emergency_stop" or "emergency_withdraw"
//   ASSET_ID       — the numeric asset ID
//   TOKEN_ID       — token ID to withdraw (only for emergency_withdraw)
//   NETWORK, TAG, SOURCE_SECRET
//
// Requires EMERGENCY_ROLE for emergency_stop (Register).
// Requires DEFAULT_ADMIN_ROLE or REGISTER_ROLE for emergency_withdraw (Issuer).
// ============================================================================

async function emergencyStop(
    deployer: MultiContractDeployer,
    registerAddress: string,
    callerAddress: string,
    assetId: number
): Promise<void> {
    console.log(`\n🚨 Calling emergency_stop on asset ID ${assetId}...`);
    await deployer.invokeContract(registerAddress, "emergency_stop", [
        nativeToScVal(callerAddress, { type: "address" }),
        nativeToScVal(assetId, { type: "u64" }),
    ]);
    console.log(`✅ Asset ${assetId} is now in EmergencyStop state.`);
    console.log("   ⚠️  This is permanent — the asset cannot be re-enabled.\n");
}

async function emergencyWithdraw(
    deployer: MultiContractDeployer,
    issuerAddress: string,
    callerAddress: string,
    tokenId: number
): Promise<void> {
    console.log(`\n💸 Calling emergency_withdraw for token ID ${tokenId}...`);
    await deployer.invokeContract(issuerAddress, "emergency_withdraw", [
        nativeToScVal(callerAddress, { type: "address" }),
        nativeToScVal(tokenId, { type: "u32" }),
    ]);
    console.log(`✅ Collateral for token ${tokenId} withdrawn to treasury.\n`);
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
    if (action !== "emergency_stop" && action !== "emergency_withdraw") {
        throw new Error('ACTION_NAME must be "emergency_stop" or "emergency_withdraw"');
    }

    const assetId = Number(process.env.ASSET_ID || "0");
    if (!assetId || assetId <= 0) {
        throw new Error("Please set a valid ASSET_ID environment variable");
    }

    const deployer = new MultiContractDeployer(config);
    await deployer.init();
    const callerAddress = deployer.getPublicAddress();

    // Resolve Register and Issuer contracts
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

    const issuerInfo = deployer.deploymentManager.getDeployment(
        deployer.tag,
        deployer.network,
        `Issuer-${assetId}-Contract`
    );
    if (issuerInfo === null) {
        console.log(`❌ Issuer-${assetId}-Contract not found in deployments. Aborting.\n`);
        return;
    }
    const issuerAddress = issuerInfo.address;

    // Fetch current asset state for context
    const assetData = await deployer.readContract(registerAddress, "fetch_asset_data", [
        nativeToScVal(assetId, { type: "u64" }),
    ]);
    if (assetData === null) {
        console.log(`❌ Asset ID ${assetId} not found in Register. Aborting.\n`);
        return;
    }

    console.log("\n🚨 EMERGENCY OPERATION — READ CAREFULLY");
    console.log("=".repeat(60));
    console.log(`   Action         : ${action}`);
    console.log(`   Asset ID       : ${assetId}`);
    console.log(`   Current status : ${JSON.stringify(assetData.status)}`);
    console.log(`   Caller         : ${callerAddress}`);
    console.log(`   Register       : ${registerAddress}`);
    console.log(`   Issuer         : ${issuerAddress}`);
    console.log(`   Network        : ${network}  |  Tag : ${tag}`);

    if (action === "emergency_stop") {
        console.log(
            "\n⚠️  emergency_stop is IRREVERSIBLE. The asset will be permanently disabled."
        );
        console.log(
            "   Run emergency_withdraw for each token_id AFTER this step to drain the vault."
        );
    }

    if (action === "emergency_withdraw") {
        const tokenId = Number(process.env.TOKEN_ID || "0");
        if (!tokenId || tokenId <= 0) {
            throw new Error(
                "Please set a valid TOKEN_ID environment variable for emergency_withdraw"
            );
        }
        console.log(`   Token ID       : ${tokenId}`);

        const confirmed = await deployer.deploymentManager.promptConfirmation(
            `Confirm emergency_withdraw for token ${tokenId} on asset ${assetId}?`
        );
        if (!confirmed) {
            console.log("❌ emergency_withdraw cancelled.\n");
            return;
        }
        await emergencyWithdraw(deployer, issuerAddress, callerAddress, tokenId);
        return;
    }

    // emergency_stop — double confirmation because it is irreversible
    const firstConfirm = await deployer.deploymentManager.promptConfirmation(
        "Are you sure you want to call emergency_stop? This CANNOT be undone."
    );
    if (!firstConfirm) {
        console.log("❌ emergency_stop cancelled.\n");
        return;
    }
    const secondConfirm = await deployer.deploymentManager.promptConfirmation(
        "Final confirmation: proceed with emergency_stop?"
    );
    if (!secondConfirm) {
        console.log("❌ emergency_stop cancelled.\n");
        return;
    }

    await emergencyStop(deployer, registerAddress, callerAddress, assetId);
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
