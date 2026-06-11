import { Keypair, nativeToScVal, xdr } from "@stellar/stellar-sdk";
import dotenv from "dotenv";
import { MultiContractDeployer } from "../deploy/multi-contract-deploy";
import { DeploymentConfig } from "../deploy/contracts.configs";

// ============================================================================
// MAIN Execution / Configuration / Query SCRIPT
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

    let usdyName: string = "Ondo U.S. Dollar Yield-Contract";
    let benjiName: string = "Franklin OnChain U.S. Government Money Fund-Contract";

    let toAddress: string = deployerAddress;
    let amount: number = 1000;

    let tokens: string[] = [usdyName, benjiName];

    for (let index = 0; index < tokens.length; index++) {
        let tokenName = tokens[index];
        let isTokenPresent = deployer.deploymentManager.getDeployment(
            deployer.tag,
            deployer.network,
            tokenName
        );
        if (isTokenPresent === null) {
            console.log(`❌ ${tokenName} Token Deployment is not present, Please check Details.\n`);
            return;
        }
        let tokenAddress: string = isTokenPresent?.address;

        let decimalsResult: any = await deployer.readContract(tokenAddress, "decimals", []);
        let decimals: number = Number(decimalsResult);
        let multiplier = Math.pow(10, decimals);
        console.log(tokenAddress, decimals, multiplier, amount);
        let amountToMint = (BigInt(amount) * BigInt(multiplier)).toString();

        await deployer.invokeContract(tokenAddress, "mint", [
            nativeToScVal(deployerAddress, { type: "address" }),
            nativeToScVal(toAddress, { type: "address" }),
            nativeToScVal(amountToMint, { type: "u128" }),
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
