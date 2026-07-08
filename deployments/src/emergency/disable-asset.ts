import { nativeToScVal } from "@stellar/stellar-sdk";
import { loadContext, requireDeployment, requireEnvInt } from "../utils/script-context";
import type { MultiContractDeployer } from "../deploy/multi-contract-deploy";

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

export async function main() {
    const { deployer, caller: callerAddress, network, tag } = await loadContext();

    const action = process.env.ACTION_NAME || "";
    if (action !== "disable_asset" && action !== "enable_asset") {
        console.error('❌  ACTION_NAME must be "disable_asset" or "enable_asset"');
        process.exit(1);
    }

    const assetId = requireEnvInt("ASSET_ID");
    const registerAddress = requireDeployment(deployer, "RegisterContract");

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
    const { Command } = require("commander");
    const program = new Command();
    program
        .name("disable-asset")
        .description("Block or re-open deposits for an asset in the Register")
        .requiredOption("-a, --action <action>", '"disable_asset" or "enable_asset"')
        .requiredOption("-i, --asset-id <id>", "Numeric asset ID")
        .addHelpText(
            "after",
            `
Notes:
  disable_asset blocks new deposits while keeping existing positions intact.
  enable_asset re-opens deposits after the issue is resolved.
  Requires REGISTER_ROLE on the caller account.

Env:
  SOURCE_SECRET, NETWORK, TAG, DEPLOYMENT_FILE_PATH

Examples:
  NETWORK=mainnet TAG=mainnet bun run src/emergency/disable-asset.ts -a disable_asset -i 1
  NETWORK=mainnet TAG=mainnet bun run src/emergency/disable-asset.ts -a enable_asset  -i 1`
        );
    program.parse(process.argv);
    const opts = program.opts() as { action: string; assetId: string };
    process.env.ACTION_NAME = opts.action;
    process.env.ASSET_ID = opts.assetId;
    main().catch((error) => {
        console.error("Fatal error:", error);
        process.exit(1);
    });
}
