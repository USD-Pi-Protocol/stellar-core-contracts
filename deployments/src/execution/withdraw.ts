import { Keypair, nativeToScVal, xdr } from "@stellar/stellar-sdk";
import dotenv from "dotenv";
import { MultiContractDeployer } from "../deploy/multi-contract-deploy";
import { DeploymentConfig } from "../deploy/contracts.configs";

// ============================================================================
// EXECUTION — Withdraw
//
// Withdraws a position identified by TOKEN_ID from an asset issuer.
// The caller must own the YLD NFT. The flow is:
//   1. Approve YLD token_id for Core contract (so Core can burn it)
//   2. Approve USST (full balance) for Core contract (so Core can burn the debt)
//   3. Call issuer.withdraw(caller, token_id, min_asset_receive)
//
// Required env:
//   ASSET_ID          — asset the position belongs to
//   TOKEN_ID          — YLD NFT token ID to withdraw
//   MIN_ASSET_RECEIVE — minimum collateral to receive back (slippage guard, u128)
//                       set to "0" to accept any amount
//   NETWORK, TAG, SOURCE_SECRET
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

    const tokenId = Number(process.env.TOKEN_ID || "0");
    if (!tokenId || tokenId <= 0) {
        throw new Error("Please set a valid TOKEN_ID environment variable");
    }

    const minAssetReceive: string = process.env.MIN_ASSET_RECEIVE || "0";

    const deployer = new MultiContractDeployer(config);
    await deployer.init();
    const callerAddress = deployer.getPublicAddress();

    // Resolve contract addresses
    const registerInfo = deployer.deploymentManager.getDeployment(
        deployer.tag,
        deployer.network,
        "RegisterContract"
    );
    if (registerInfo === null) {
        console.log("❌ RegisterContract not found in deployments. Aborting.\n");
        return;
    }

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

    const usstInfo = deployer.deploymentManager.getDeployment(
        deployer.tag,
        deployer.network,
        "UsstToken"
    );
    if (usstInfo === null) {
        console.log("❌ UsstToken not found in deployments. Aborting.\n");
        return;
    }
    const usstAddress = usstInfo.address;

    const yldInfo = deployer.deploymentManager.getDeployment(
        deployer.tag,
        deployer.network,
        "YldToken"
    );
    if (yldInfo === null) {
        console.log("❌ YldToken not found in deployments. Aborting.\n");
        return;
    }
    const yldAddress = yldInfo.address;

    // Fetch Core address from Register (approvals go to Core)
    const coreAddress: string = await deployer.readContract(
        registerInfo.address,
        "fetch_core",
        []
    );

    // Show current USST balance so the operator can verify
    const usstBalance: string = await deployer.readContract(usstAddress, "balance", [
        nativeToScVal(callerAddress, { type: "address" }),
    ]);

    console.log(`\n📥 Withdraw Position`);
    console.log(`   Asset ID          : ${assetId}`);
    console.log(`   Token ID          : ${tokenId}`);
    console.log(`   Min asset receive : ${minAssetReceive}`);
    console.log(`   USST balance      : ${usstBalance}`);
    console.log(`   Caller            : ${callerAddress}`);
    console.log(`   Issuer            : ${issuerAddress}`);
    console.log(`   Core (approvals)  : ${coreAddress}`);
    console.log(`   Network           : ${network}  |  Tag : ${tag}`);

    const confirmed = await deployer.deploymentManager.promptConfirmation(
        `Confirm withdraw for token ${tokenId}?`
    );
    if (!confirmed) {
        console.log("❌ Withdraw cancelled.\n");
        return;
    }

    // Step 1 — Approve YLD token for Core (so Core can burn it)
    const latestLedger = await deployer.getCurrentLedgerSequence();
    const liveUntilLedger = latestLedger + 100000;

    console.log(`\n1️⃣  Approving YLD token ${tokenId} for Core...`);
    await deployer.invokeContract(yldAddress, "approve", [
        nativeToScVal(callerAddress, { type: "address" }),
        nativeToScVal(coreAddress, { type: "address" }),
        nativeToScVal(tokenId, { type: "u32" }),
        nativeToScVal(liveUntilLedger, { type: "u32" }),
    ]);
    console.log("   ✅ YLD approval set.\n");

    // Step 2 — Approve USST (max) for Core (so Core can burn the debt)
    const maxUsst = BigInt("170141183460469231731687303715884105727"); // i128::MAX
    console.log(`2️⃣  Approving USST for Core (max amount)...`);
    await deployer.invokeContract(usstAddress, "approve", [
        nativeToScVal(callerAddress, { type: "address" }),
        nativeToScVal(coreAddress, { type: "address" }),
        nativeToScVal(maxUsst.toString(), { type: "i128" }),
        nativeToScVal(liveUntilLedger, { type: "u32" }),
    ]);
    console.log("   ✅ USST approval set.\n");

    // Step 3 — Call withdraw on Issuer
    // min_asset_receive is Option<u128>: pass scvVoid for None, or u128 for Some
    const minAssetScVal: xdr.ScVal =
        minAssetReceive === "0"
            ? xdr.ScVal.scvVoid()
            : nativeToScVal(minAssetReceive, { type: "u128" });

    console.log(`3️⃣  Calling withdraw on Issuer...`);
    await deployer.invokeContract(issuerAddress, "withdraw", [
        nativeToScVal(callerAddress, { type: "address" }),
        nativeToScVal(tokenId, { type: "u32" }),
        minAssetScVal,
    ]);

    console.log(`\n✅ Withdraw complete for token ${tokenId}.\n`);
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
