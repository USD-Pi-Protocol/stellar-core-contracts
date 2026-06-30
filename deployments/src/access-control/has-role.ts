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

    // Plesse Add contract addresses here
    let contracts: string[] = ["UsstToken", "RegisterContract", "CoreContract"];

    // User Account Address which will receive Access
    let account: string = deployerAddress;
    // Role Name
    let roles: string[] = ["YIELD_DISTRIBUTOR_ROLE", "DEFAULT_ADMIN_ROLE"];

    for (let index = 0; index < contracts.length; index++) {
        let contractName = contracts[index];
        let isPresent = deployer.deploymentManager.getDeployment(
            deployer.tag,
            deployer.network,
            contractName
        );
        if (isPresent === null) {
            console.log(
                `❌ ${contractName} Token Deployment is not present, Please check Details.\n`
            );
            return;
        }
        let contractAddress: string = isPresent?.address;

        for (let i = 0; i < roles.length; i++) {
            let role: string = roles[i];
            let hasRole: boolean = await deployer.readContract(contractAddress, "has_role", [
                nativeToScVal(account, { type: "address" }),
                nativeToScVal(role, { type: "string" }),
            ]);
            let status = hasRole ? "Does Have" : "Does Not Have";
            console.log(`For Contract ${contractAddress}, User ${account} ${status} Role ${role}`);
        }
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
