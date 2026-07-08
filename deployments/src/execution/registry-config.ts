import { nativeToScVal, xdr } from "@stellar/stellar-sdk";
import { loadContext, requireDeployment } from "../utils/script-context";
import type { MultiContractDeployer } from "../deploy/multi-contract-deploy";

async function fetchAssetData(
    deployer: MultiContractDeployer,
    registerAddress: string,
    deployerAddress: string
) {
    const assetId = Number(process.env.ASSET_ID);

    const args: xdr.ScVal[] = [nativeToScVal(assetId, { type: "u64" })];

    let response = await deployer.readContract(registerAddress, "fetch_asset_data", args);
    console.log(response);
}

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

// ============================================================================
// MAIN Execution / Configuration / Query SCRIPT
// ============================================================================

async function main() {
    const { deployer, caller: deployerAddress } = await loadContext();

    const registerAddress = requireDeployment(deployer, "RegisterContract");

    switch (process.env.ACTION_NAME) {
        case "fetch_asset_data":
            await fetchAssetData(deployer, registerAddress, deployerAddress);
            break;
        case "set_cut":
            await setHairCut(deployer, registerAddress, deployerAddress);
            break;
        case "set_limits":
            await setLimits(deployer, registerAddress);
            break;
        case "set_fees":
            await setFees(deployer, registerAddress);
            break;

        case "set_durations":
            await setDurations(deployer, registerAddress);
            break;

        case "set_additional_buffer":
            await setAdditionalBuffer(deployer, registerAddress);
            break;

        case "set_oracle":
            await setOracle(deployer, registerAddress);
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
