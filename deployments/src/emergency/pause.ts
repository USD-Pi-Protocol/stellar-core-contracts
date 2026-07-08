import { nativeToScVal } from "@stellar/stellar-sdk";
import { loadContext } from "../utils/script-context";
import type { MultiContractDeployer } from "../deploy/multi-contract-deploy";

// ============================================================================
// EMERGENCY — Pause / Unpause Token Contracts
//
// Pauses or unpauses protocol-level minting and burning on USST and YLD tokens.
// Regular user-to-user transfers are NOT affected by the pause.
//
// Required env:
//   ACTION_NAME   — "pause" or "unpause"
//   NETWORK, TAG, SOURCE_SECRET
//
// Requires PAUSE_ROLE on the caller account.
// ============================================================================

async function pauseContract(
    deployer: MultiContractDeployer,
    contractName: string,
    contractAddress: string,
    callerAddress: string
): Promise<void> {
    console.log(`\n⏸️  Pausing ${contractName} => ${contractAddress}`);
    await deployer.invokeContract(contractAddress, "pause", [
        nativeToScVal(callerAddress, { type: "address" }),
    ]);
    console.log(`✅ ${contractName} paused.\n`);
}

async function unpauseContract(
    deployer: MultiContractDeployer,
    contractName: string,
    contractAddress: string,
    callerAddress: string
): Promise<void> {
    console.log(`\n▶️  Unpausing ${contractName} => ${contractAddress}`);
    await deployer.invokeContract(contractAddress, "unpause", [
        nativeToScVal(callerAddress, { type: "address" }),
    ]);
    console.log(`✅ ${contractName} unpaused.\n`);
}

// ============================================================================
// MAIN
// ============================================================================

export async function main() {
    const { deployer, caller: callerAddress, network, tag } = await loadContext();

    const action = process.env.ACTION_NAME || "";
    if (action !== "pause" && action !== "unpause") {
        console.error('❌  ACTION_NAME must be "pause" or "unpause"');
        process.exit(1);
    }

    // Both USST and YLD are paused together — partial pause is not meaningful
    const contractNames = ["UsstToken", "YldToken"];
    const contracts: { name: string; address: string }[] = [];

    for (const name of contractNames) {
        const info = deployer.deploymentManager.getDeployment(deployer.tag, deployer.network, name);
        if (info === null) {
            console.log(`❌ ${name} not found in deployments — skipping.\n`);
            continue;
        }
        contracts.push({ name, address: info.address });
    }

    if (contracts.length === 0) {
        console.log("❌ No contracts found. Aborting.\n");
        return;
    }

    console.log(`\n⚠️  About to ${action.toUpperCase()} the following contracts:`);
    contracts.forEach((c) => console.log(`   ${c.name} — ${c.address}`));
    console.log(`   Caller  : ${callerAddress}`);
    console.log(`   Network : ${network}  |  Tag : ${tag}`);

    if (action === "pause") {
        console.log(
            "\n⚠️  WARNING: Pausing halts all protocol minting and burning (deposits + withdrawals)."
        );
        console.log("   User-to-user token transfers are unaffected.");
    }

    const confirmed = await deployer.deploymentManager.promptConfirmation(
        `Confirm ${action.toUpperCase()} on all listed contracts?`
    );
    if (!confirmed) {
        console.log(`❌ ${action} cancelled.\n`);
        return;
    }

    for (const contract of contracts) {
        if (action === "pause") {
            await pauseContract(deployer, contract.name, contract.address, callerAddress);
        } else {
            await unpauseContract(deployer, contract.name, contract.address, callerAddress);
        }
    }

    console.log(`\n✅ ${action.toUpperCase()} complete on all contracts.`);
}

// ============================================================================
// RUN
// ============================================================================

if (require.main === module) {
    const { Command } = require("commander");
    const program = new Command();
    program
        .name("pause")
        .description("Pause or unpause protocol minting and burning on USST and YLD")
        .requiredOption("-a, --action <action>", '"pause" or "unpause"')
        .addHelpText(
            "after",
            `
Notes:
  Pausing halts all protocol minting and burning (deposits + withdrawals).
  User-to-user token transfers are NOT affected.
  Requires PAUSE_ROLE on the caller account.

Env:
  SOURCE_SECRET, NETWORK, TAG, DEPLOYMENT_FILE_PATH

Examples:
  NETWORK=mainnet TAG=mainnet bun run src/emergency/pause.ts -a pause
  NETWORK=mainnet TAG=mainnet bun run src/emergency/pause.ts -a unpause`
        );
    program.parse(process.argv);
    const opts = program.opts() as { action: string };
    process.env.ACTION_NAME = opts.action;
    main().catch((error) => {
        console.error("Fatal error:", error);
        process.exit(1);
    });
}
