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
    const { Command } = require("commander");
    const program = new Command();
    program
        .name("distribute-yield")
        .description("Trigger yield distribution on a YieldDistributor contract")
        .requiredOption("-i, --asset-id <id>", "Numeric asset ID")
        .requiredOption("-m, --amount <amount>", "Reward amount in token base units (u128)")
        .addHelpText(
            "after",
            `
Notes:
  Requires YIELD_DISTRIBUTOR_ROLE on the caller account.

Env:
  SOURCE_SECRET, NETWORK, TAG, DEPLOYMENT_FILE_PATH

Examples:
  NETWORK=mainnet TAG=mainnet bun run src/execution/distribute-yield.ts -i 1 -m 1000000000`
        );
    program.parse(process.argv);
    const opts = program.opts() as { assetId: string; amount: string };
    process.env.ASSET_ID = opts.assetId;
    process.env.REWARD_AMOUNT = opts.amount;
    main().catch((error) => {
        console.error("Fatal error:", error);
        process.exit(1);
    });
}
