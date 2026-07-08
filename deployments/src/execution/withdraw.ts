import { nativeToScVal, xdr } from "@stellar/stellar-sdk";
import { loadContext, requireDeployment, requireEnvInt } from "../utils/script-context";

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

export async function main() {
    const { deployer, caller: callerAddress, network, tag } = await loadContext();

    const assetId = requireEnvInt("ASSET_ID");
    const tokenId = requireEnvInt("TOKEN_ID");
    const minAssetReceive: string = process.env.MIN_ASSET_RECEIVE || "0";

    const registerAddress = requireDeployment(deployer, "RegisterContract");
    const issuerAddress = requireDeployment(deployer, `Issuer-${assetId}-Contract`);
    const usstAddress = requireDeployment(deployer, "UsstToken");
    const yldAddress = requireDeployment(deployer, "YldToken");

    const coreAddress: string = await deployer.readContract(registerAddress, "fetch_core", []);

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
    const { Command } = require("commander");
    const program = new Command();
    program
        .name("withdraw")
        .description("Withdraw a position: burns the YLD NFT and returns collateral to the caller")
        .requiredOption("-i, --asset-id <id>", "Asset ID the position belongs to")
        .requiredOption("-t, --token-id <id>", "YLD NFT token ID to withdraw")
        .option(
            "-m, --min-receive <amount>",
            "Min collateral to receive back (u128, slippage guard)",
            "0"
        )
        .addHelpText(
            "after",
            `
Notes:
  Flow: approve YLD for Core → approve USST (max) for Core → call Issuer.withdraw.
  Set --min-receive to 0 to accept any collateral amount.
  Caller must own the YLD NFT identified by --token-id.

Env:
  SOURCE_SECRET, NETWORK, TAG, DEPLOYMENT_FILE_PATH

Examples:
  NETWORK=mainnet TAG=mainnet bun run src/execution/withdraw.ts -i 1 -t 7
  NETWORK=mainnet TAG=mainnet bun run src/execution/withdraw.ts -i 1 -t 7 -m 990000000`
        );
    program.parse(process.argv);
    const opts = program.opts() as { assetId: string; tokenId: string; minReceive: string };
    process.env.ASSET_ID = opts.assetId;
    process.env.TOKEN_ID = opts.tokenId;
    process.env.MIN_ASSET_RECEIVE = opts.minReceive;
    main().catch((error) => {
        console.error("Fatal error:", error);
        process.exit(1);
    });
}
