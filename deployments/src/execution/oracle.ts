import { nativeToScVal, xdr } from "@stellar/stellar-sdk";
import dotenv from "dotenv";
import { MultiContractDeployer } from "../deploy/multi-contract-deploy";
import { DeploymentConfig } from "../deploy/contracts.configs";

async function setHairCut(
    deployer: MultiContractDeployer,
    registerAddress: string,
    deployerAddress: string
) {
    const assetId = Number(process.env.ASSET_ID);
    const hairCutValue = "1000000";

    const args: xdr.ScVal[] = [
        nativeToScVal(deployer.getPublicAddress(), { type: "address" }),
        nativeToScVal(assetId, { type: "u64" }),
        nativeToScVal(hairCutValue, { type: "u128" }),
    ];

    const confirmed = await deployer.deploymentManager.promptConfirmation(
        "Do you want to update the Hair Cut on Registry Contract?"
    );
    if (!confirmed) {
        console.log("❌ Hair Cut update Invocation cancelled.\n");
    }
    await deployer.invokeContract(registerAddress, "set_cut", args);
}

async function setLimits(deployer: MultiContractDeployer, registerAddress: string) {
    const assetId = Number(process.env.ASSET_ID);
    const limit = "1000000";
    const min_deposit_amount = "1000000";

    const args: xdr.ScVal[] = [
        nativeToScVal(deployer.getPublicAddress(), { type: "address" }),
        nativeToScVal(assetId, { type: "u64" }),
        nativeToScVal(limit, { type: "u128" }),
        nativeToScVal(min_deposit_amount, { type: "u128" }),
    ];

    const confirmed = await deployer.deploymentManager.promptConfirmation(
        "Do you want to Invoke the SetLimits on Registry Contract?"
    );
    if (!confirmed) {
        console.log("❌ SetLimits update Invocation cancelled.\n");
    }
    await deployer.invokeContract(registerAddress, "set_limits", args);
}

async function setFees(deployer: MultiContractDeployer, registerAddress: string) {
    const assetId = Number(process.env.ASSET_ID);

    const deposit_fee = "1000000";
    const withdraw_fee = "1000000";
    const yield_fee = "1000000";
    const insurance_fee = "1000000";

    const args: xdr.ScVal[] = [
        nativeToScVal(deployer.getPublicAddress(), { type: "address" }),
        nativeToScVal(assetId, { type: "u64" }),
        nativeToScVal(deposit_fee, { type: "u128" }),
        nativeToScVal(withdraw_fee, { type: "u128" }),
        nativeToScVal(yield_fee, { type: "u128" }),
        nativeToScVal(insurance_fee, { type: "u128" }),
    ];

    const confirmed = await deployer.deploymentManager.promptConfirmation(
        "Do you want to invoke the SetFees on Registry Contract?"
    );
    if (!confirmed) {
        console.log("❌ SetFees Invocation cancelled.\n");
    }
    await deployer.invokeContract(registerAddress, "set_fees", args);
}

async function setDurations(deployer: MultiContractDeployer, registerAddress: string) {
    const assetId = Number(process.env.ASSET_ID);
    const duration = "1000000";
    const yield_duration = "1000000";

    const args = [
        nativeToScVal(deployer.getPublicAddress(), { type: "address" }),
        nativeToScVal(assetId, { type: "u64" }),
        nativeToScVal(duration, { type: "u64" }),
        nativeToScVal(yield_duration, { type: "u64" }),
    ];

    const confirmed = await deployer.deploymentManager.promptConfirmation(
        "Do you want to Invoke the setDurations on Registry Contract?"
    );
    if (!confirmed) {
        console.log("❌ SetDurations Invocation cancelled.\n");
    }
    await deployer.invokeContract(registerAddress, "set_durations", args);
}

async function setAdditionalBuffer(deployer: MultiContractDeployer, registerAddress: string) {
    const assetId = Number(process.env.ASSET_ID);
    const additionalBuffer = "";

    const args: xdr.ScVal[] = [
        nativeToScVal(deployer.getPublicAddress(), { type: "address" }),
        nativeToScVal(assetId, { type: "u64" }),
        nativeToScVal(Buffer.from(additionalBuffer), { type: "bytes" }),
    ];

    const confirmed = await deployer.deploymentManager.promptConfirmation(
        "Do you want to invoke the setAdditionalBuffer on Registry Contract?"
    );
    if (!confirmed) {
        console.log("❌ SetAdditionalBuffer update Invocation cancelled.\n");
    }
    await deployer.invokeContract(registerAddress, "set_additional_buffer", args);
}

async function setOracle(deployer: MultiContractDeployer, registerAddress: string) {
    const assetId = Number(process.env.ASSET_ID);
    const oracle = "address";

    const args: xdr.ScVal[] = [
        nativeToScVal(deployer.getPublicAddress(), { type: "address" }),
        nativeToScVal(assetId, { type: "u64" }),
        nativeToScVal(oracle, { type: "address" }),
    ];
    const confirmed = await deployer.deploymentManager.promptConfirmation(
        "Do you want to update the Oracle Address on Registry Contract?"
    );
    if (!confirmed) {
        console.log("❌ Oracle update Invocation cancelled.\n");
    }
    await deployer.invokeContract(registerAddress, "set_oracle", args);
}

async function getPriceData(deployer: MultiContractDeployer, contractAddress: string) {
    const args: xdr.ScVal[] = [];
    let value = await deployer.readContract(contractAddress, "get_price_data", args);
    console.log(value);
}

async function setPriceData(deployer: MultiContractDeployer, contractAddress: string) {
    const price = "1010000000";

    const args: xdr.ScVal[] = [nativeToScVal(price, { type: "u128" })];

    const confirmed = await deployer.deploymentManager.promptConfirmation(
        "Do you want to invoke the SetPriceData on Mock RWA Oracle Contract?"
    );
    if (!confirmed) {
        console.log("❌ SetPriceData Invocation cancelled.\n");
    }
    await deployer.invokeContract(contractAddress, "set_price_data", args);
}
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
    await deployer.init();
    const deployerAddress = deployer.getPublicAddress();

    let assetId = process.env.ASSET_ID;
    let oracleContractName = `Oracle-${assetId}-Contract`;
    let oracleContractInfo = deployer.deploymentManager.getDeployment(
        deployer.tag,
        deployer.network,
        oracleContractName
    );
    if (oracleContractInfo === null) {
        console.log("❌ Oracle Deployment is not present, Asset Deposit cancelled.\n");
        return;
    }
    let oracleAddress: string = oracleContractInfo.address;
    let mockRwaContractName = `MockRWA-${assetId}-Contract`;
    let mockRwaContractInfo = deployer.deploymentManager.getDeployment(
        deployer.tag,
        deployer.network,
        mockRwaContractName
    );
    if (mockRwaContractInfo === null) {
        console.log("❌ Mock RWA Deployment is not present, Asset Deposit cancelled.\n");
        return;
    }
    let mockRwaAddress: string = mockRwaContractInfo.address;

    console.log("Action =>", process.env.ACTION_NAME);
    switch (process.env.ACTION_NAME) {
        case "enable_oracle":
            await setHairCut(deployer, oracleAddress, deployerAddress);
            break;
        case "disable_oracle":
            await setLimits(deployer, oracleAddress);
            break;
        case "set_price_decimals":
            await setFees(deployer, oracleAddress);
            break;

        case "set_price_threshold":
            await setDurations(deployer, oracleAddress);
            break;

        case "get_price_decimals":
            await setAdditionalBuffer(deployer, oracleAddress);
            break;

        case "fetch_price_threshold":
            await setOracle(deployer, oracleAddress);
            break;

        case "get_rwa_oracle":
            await setDurations(deployer, oracleAddress);
            break;

        case "fetch_price":
            await setAdditionalBuffer(deployer, oracleAddress);
            break;

        case "fetch_forward_price":
            await setOracle(deployer, oracleAddress);
            break;

        case "fetch_inverse_prices":
            await setOracle(deployer, oracleAddress);
            break;

        case "get_price_data":
            await getPriceData(deployer, mockRwaAddress);
            break;

        case "set_price_data":
            await setPriceData(deployer, mockRwaAddress);
            break;

        default:
            throw new Error("Unknown action");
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
