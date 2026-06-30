import { Fireblocks } from "@fireblocks/ts-sdk";
import * as dotenv from "dotenv";
dotenv.config();

export async function getSignerAddress(
    signer: Fireblocks,
    vaultId: string,
    assetId: string
): Promise<string> {
    // ── Step 1: Fetch the deposit address ──────────────────────────────────
    console.log("\nStep 3: Fetching Signer Stellar address...");
    const result = await signer.vaults.getVaultAccountAssetAddressesPaginated({
        vaultAccountId: vaultId,
        assetId: assetId,
    });

    const addresses = result.data?.addresses;
    if (!addresses || addresses.length === 0) {
        console.error("Still no address found after activation. Try again in a moment.");
        return "";
    }

    console.log("\n✅ === Your Fireblocks Stellar Testnet Address ===");
    addresses.forEach((addr: any, i: number) => {
        console.log(`[${i}] Address : ${addr.address}`);
    });

    return addresses[0].address ? addresses[0].address : "";
}
