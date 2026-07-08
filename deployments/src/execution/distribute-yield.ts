import { nativeToScVal } from "@stellar/stellar-sdk";
import {
    loadContext,
    requireDeployment,
    requireEnvInt,
    requireEnvStr,
} from "../utils/script-context";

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

export async function main() {
    const { deployer, caller: callerAddress, network, tag } = await loadContext();

    const assetId = requireEnvInt("ASSET_ID");
    const rewardAmount = requireEnvStr("REWARD_AMOUNT");
    const distributorName = `YieldDistributor-${assetId}-Contract`;
    const distributorAddress = requireDeployment(deployer, distributorName);

    console.log(`\n📤 Distribute Yield`);
    console.log(`   Asset ID      : ${assetId}`);
    console.log(`   Distributor   : ${distributorAddress}`);
    console.log(`   Reward amount : ${rewardAmount}`);
    console.log(`   Caller        : ${callerAddress}`);
    console.log(`   Network       : ${network}  |  Tag : ${tag}`);

    const confirmed = await deployer.deploymentManager.promptConfirmation(
        "Confirm distribute_reward call?"
    );
    if (!confirmed) {
        console.log("❌ Distribute yield cancelled.\n");
        return;
    }

    await deployer.invokeContract(distributorAddress, "distribute_reward", [
        nativeToScVal(callerAddress, { type: "address" }),
        nativeToScVal(rewardAmount, { type: "u128" }),
    ]);

    console.log(`\n✅ Yield distributed successfully for asset ${assetId}.`);
    console.log(`   Amount : ${rewardAmount}\n`);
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
