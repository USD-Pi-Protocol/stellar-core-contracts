import { nativeToScVal } from "@stellar/stellar-sdk";
import dotenv from "dotenv";
import { MultiContractDeployer } from "../deploy/multi-contract-deploy";
import { DeploymentConfig } from "../deploy/contracts.configs";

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
    if (action !== "pause" && action !== "unpause") {
        throw new Error('ACTION_NAME must be "pause" or "unpause"');
    }

    const deployer = new MultiContractDeployer(config);
    await deployer.init();
    const callerAddress = deployer.getPublicAddress();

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
    main().catch((error) => {
        console.error("Fatal error:", error);
        process.exit(1);
    });
}
