import { Keypair, nativeToScVal, xdr } from "@stellar/stellar-sdk";
import dotenv from "dotenv";
import { MultiContractDeployer } from "../deploy/multi-contract-deploy";
import { DeploymentConfig } from "../deploy/contracts.configs";

// ============================================================================
// MAIN Execution / Configuration / Query SCRIPT
// ============================================================================

export async function deposit(assetToBeDeposited: string) {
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
    await deployer.init();
    const deployerAddress = deployer.getPublicAddress();

    let assetId: number;
    if (assetToBeDeposited == "") {
        assetId = await deployer.deploymentManager.selectOption(
            "Kindly provide AssetId which you want to Deposit."
        );
    } else {
        assetId = Number(assetToBeDeposited);
    }

    let registerContractInfo = deployer.deploymentManager.getDeployment(
        deployer.tag,
        deployer.network,
        "RegisterContract"
    );
    if (registerContractInfo === null) {
        console.log("❌ Register Deployment is not present, Asset Deposit cancelled.\n");
        return;
    }
    let registerAddress: string = registerContractInfo.address;
    let assetInfo = await deployer.readContract(registerAddress, "fetch_asset_data", [
        nativeToScVal(assetId, { type: "u64" }),
    ]);
    if (assetInfo === null) {
        console.log(
            "❌ Asset Data Not Found, Asset Deposit cancelled. AssetId =?",
            assetId,
            assetInfo
        );
        return;
    }

    let issuerAddress: string = assetInfo.issuer;
    let tokenAddress: string = assetInfo.token;

    let amount: number = 1756139;
    let decimalsResult: any = await deployer.readContract(tokenAddress, "decimals", []);
    let decimals: number = Number(decimalsResult);
    let multiplier = Math.pow(10, decimals);
    console.log(tokenAddress, decimals, multiplier, amount);
    let amountToDeposit = (BigInt(amount) * BigInt(multiplier)).toString();

    let latestLedger = await deployer.getCurrentLedgerSequence();
    let liveUntilLedger: number = latestLedger + 100000;

    let currentBalance = await deployer.readContract(tokenAddress, "balance", [
        nativeToScVal(deployerAddress, { type: "address" }),
    ]);
    console.log("Present Balance ", currentBalance);
    console.log(tokenAddress, deployerAddress, issuerAddress, amountToDeposit, liveUntilLedger);
    await deployer.invokeContract(tokenAddress, "approve", [
        nativeToScVal(deployerAddress, { type: "address" }),
        nativeToScVal(issuerAddress, { type: "address" }),
        nativeToScVal(amountToDeposit, { type: "i128" }),
        nativeToScVal(liveUntilLedger, { type: "u32" }),
    ]);

    console.log("Calling on Issuer Contract ", issuerAddress);
    console.log("caller", deployerAddress);
    console.log("asset_value", amountToDeposit);
    await deployer.invokeContract(issuerAddress, "deposit", [
        nativeToScVal(deployerAddress, { type: "address" }),
        nativeToScVal(amountToDeposit, { type: "u128" }),
        nativeToScVal(0, { type: "u128" }),
    ]);
}

// ============================================================================
// RUN
// ============================================================================

if (require.main === module) {
    deposit("").catch((error) => {
        console.error("Fatal error:", error);
        process.exit(1);
    });
}
