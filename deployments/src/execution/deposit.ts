import { nativeToScVal } from "@stellar/stellar-sdk";
import { loadContext, requireDeployment } from "../utils/script-context";

// ============================================================================
// MAIN Execution / Configuration / Query SCRIPT
// ============================================================================

export async function deposit(assetToBeDeposited: string) {
    const { deployer, caller: deployerAddress } = await loadContext();

    let assetId: number;
    if (assetToBeDeposited == "") {
        assetId = await deployer.deploymentManager.selectOption(
            "Kindly provide AssetId which you want to Deposit."
        );
    } else {
        assetId = Number(assetToBeDeposited);
    }

    const registerAddress = requireDeployment(deployer, "RegisterContract");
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

    let amount: number = 1;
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
