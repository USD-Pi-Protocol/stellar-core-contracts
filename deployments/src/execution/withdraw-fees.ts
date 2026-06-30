import { nativeToScVal } from "@stellar/stellar-sdk";
import dotenv from "dotenv";
import { MultiContractDeployer } from "../deploy/multi-contract-deploy";
import { DeploymentConfig } from "../deploy/contracts.configs";

// ============================================================================
// EXECUTION — Withdraw Fees
//
// Transfers accumulated protocol fees (deposit fees, insurance fees, haircut)
// from the Issuer vault to the treasury address.
//
// Can be run for a single asset (set ASSET_ID) or for all deployed assets
// (leave ASSET_ID empty).
//
// Required env:
//   ASSET_ID   — (optional) specific asset to withdraw fees from;
//                leave empty to sweep fees from all deployed assets
//   NETWORK, TAG, SOURCE_SECRET
//
// Requires the caller to be the treasury address (set in Register).
// ============================================================================

async function withdrawFeesForAsset(
    deployer: MultiContractDeployer,
    issuerName: string,
    issuerAddress: string,
    callerAddress: string
): Promise<void> {
    console.log(`\n💰 withdraw_fees — ${issuerName}`);
    console.log(`   Issuer  : ${issuerAddress}`);
    console.log(`   Caller  : ${callerAddress}`);

    await deployer.invokeContract(issuerAddress, "withdraw_fees", [
        nativeToScVal(callerAddress, { type: "address" }),
    ]);

    console.log(`   ✅ Fees transferred to treasury.\n`);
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

    const assetIdEnv: string = process.env.ASSET_ID || "";

    const deployer = new MultiContractDeployer(config);
    await deployer.init();
    const callerAddress = deployer.getPublicAddress();

    // Build list of issuer contracts to sweep
    const targets: { name: string; address: string }[] = [];

    if (assetIdEnv !== "" && Number(assetIdEnv) > 0) {
        // Single asset mode
        const assetId = Number(assetIdEnv);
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
        targets.push({ name: issuerName, address: issuerInfo.address });
    } else {
        // Sweep mode — find all Issuer contracts for this tag + network
        const allContracts = deployer.deploymentManager.getDeploymentsData(
            deployer.tag,
            deployer.network
        );
        for (const [name, info] of Object.entries(allContracts)) {
            if (name.startsWith("Issuer-") && name.endsWith("-Contract")) {
                targets.push({ name, address: info.address });
            }
        }
        if (targets.length === 0) {
            console.log("❌ No Issuer contracts found in deployments. Aborting.\n");
            return;
        }
    }

    console.log(`\n💰 Withdraw Fees`);
    console.log(`   Caller  : ${callerAddress}`);
    console.log(`   Network : ${network}  |  Tag : ${tag}`);
    console.log(`   Targets :`);
    targets.forEach((t) => console.log(`     ${t.name} — ${t.address}`));

    const confirmed = await deployer.deploymentManager.promptConfirmation(
        `Confirm withdraw_fees on ${targets.length} issuer contract(s)?`
    );
    if (!confirmed) {
        console.log("❌ withdraw_fees cancelled.\n");
        return;
    }

    for (const target of targets) {
        await withdrawFeesForAsset(deployer, target.name, target.address, callerAddress);
    }

    console.log(`✅ Fee sweep complete across ${targets.length} contract(s).\n`);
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
