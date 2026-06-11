import { Keypair, nativeToScVal, xdr } from "@stellar/stellar-sdk";
import dotenv from "dotenv";
import { MultiContractDeployer } from "../deploy/multi-contract-deploy";
import { DeploymentConfig } from "../deploy/contracts.configs";

// ============================================================================
// MAIN Access Control -- SCRIPT
// ============================================================================

async function main() {
    dotenv.config();

    let network: string = process.env.NETWORK || "";
    if (network != "testnet" && network != "mainnet") {
        throw new Error("Please provide correct NETWORK environment variable");
    }
    let tag: string = process.env.TAG || "testing";
    // Configuration
    const config: DeploymentConfig = {
        network: network,
        deployerSecretKey: process.env.SOURCE_SECRET || "YOUR_SECRET_KEY",
        tag: tag,
        deploymentsFilePath: process.env.DEPLOYMENT_FILE_PATH || "./deployments.json",
    };

    if (config.deployerSecretKey === "YOUR_SECRET_KEY") {
        throw new Error("Please set DEPLOYER_SECRET_KEY environment variable");
    }

    // Initialize deployer
    const deployer = new MultiContractDeployer(config);
    const deployerAddress = Keypair.fromSecret(config.deployerSecretKey).publicKey();

    // let usdyName: string = "Ondo U.S. Dollar Yield-Contract";
    // let benjiName: string = "Franklin OnChain U.S. Government Money Fund-Contract";

    // Plesse Add contract addresses here
    let tokens: string[] = [
        "YieldDistributor-1-Contract",
        "YieldDistributor-2-Contract",
        "YieldDistributor-3-Contract",
        "YieldDistributor-4-Contract",
    ];

    // User Account Address which will receive Access
    let account: string = "GCSF3Y3ONG3KAJOEVX5V2QNGIDHIZJFGQOCVAYB6RK52ZODN72J2SKM6";
    // Role Name
    let role: string = "YIELD_DISTRIBUTOR_ROLE";

    console.log(
        `⚠️  We are about to call Revoke Role function on the contract with following details`
    );
    console.log(`⚠️  Caller => ${deployerAddress}`);
    for (let index = 0; index < tokens.length; index++) {
        let contractName = tokens[index];
        console.log(`⚠️  Contract Name => ${contractName}`);
    }
    console.log(`⚠️  Access Revoked from Address => ${account}`);
    console.log(`⚠️  Role => ${role}`);
    console.log(`⚠️  Deployment Tag => ${tag}`);
    console.log(`⚠️  Network => ${network}`);
    const confirmed = await deployer.deploymentManager.promptConfirmation(
        "Do you want to continue with this?"
    );
    if (!confirmed) {
        console.log("❌ RevokeRole process cancelled.\n");
        return;
    }
    for (let index = 0; index < tokens.length; index++) {
        let contractName = tokens[index];
        let isPresent = deployer.deploymentManager.getDeployment(
            deployer.tag,
            deployer.network,
            contractName
        );
        if (isPresent === null) {
            console.log(
                `❌ ${contractName} Token Deployment is not present, Please check Details.\n`
            );
            continue;
        }
        let tokenAddress: string = isPresent?.address;

        await deployer.invokeContract(tokenAddress, "revoke_role", [
            nativeToScVal(deployerAddress, { type: "address" }),
            nativeToScVal(account, { type: "address" }),
            nativeToScVal(role, { type: "string" }),
        ]);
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
