import { Fireblocks, BasePath } from "@fireblocks/ts-sdk";
import * as fs from "fs";
import * as dotenv from "dotenv";
dotenv.config();

// v19: set env vars before constructing Fireblocks()
process.env.FIREBLOCKS_API_KEY = process.env.FIREBLOCKS_API_KEY!;
process.env.FIREBLOCKS_SECRET_KEY = fs.readFileSync(
    process.env.FIREBLOCKS_SECRET_KEY_PATH!,
    "utf8"
);
process.env.FIREBLOCKS_BASE_PATH = BasePath.Sandbox;

const fireblocks = new Fireblocks();

async function diagnose() {
    // ── 1. List vault accounts ─────────────────────────────────────────────
    console.log("=== Vault Accounts ===");
    const vaultsRes = await fireblocks.vaults.getPagedVaultAccounts({});
    const accounts = (vaultsRes.data as any)?.accounts ?? [];

    if (accounts.length === 0) {
        console.log("No vault accounts found!");
    }

    for (const vault of accounts) {
        console.log(`\nVault ID: ${vault.id}  Name: ${vault.name}`);
        const assets = vault.assets ?? [];
        if (assets.length === 0) {
            console.log("  (no assets yet)");
        }
        for (const asset of assets) {
            console.log(
                `  Asset: ${asset.id}  Balance: ${asset.available}  Status: ${asset.status}`
            );
        }
    }

    // ── 2. Search supported Stellar assets ────────────────────────────────
    console.log("\n=== Searching Supported Stellar Assets ===");
    try {
        const assetsRes = await fireblocks.blockchainsAssets.getSupportedAssets();
        const allAssets = (assetsRes.data as any) ?? [];
        const stellarAssets = allAssets.filter((a: any) => a.id?.toUpperCase().includes("XLM"));

        if (stellarAssets.length === 0) {
            console.log("No XLM assets found — workspace may not have Stellar enabled.");
        } else {
            stellarAssets.forEach((a: any) => {
                console.log(`  ID: ${a.id}  Name: ${a.name}  Type: ${a.type}`);
            });
        }
    } catch (e: any) {
        // Fallback: assets API may have different name in some versions
        console.log("assets.getSupportedAssets error:", e?.message);
        console.log("Trying blockchains API...");
        try {
            const bcRes = await (fireblocks as any).blockchains?.getSupportedAssets?.({});
            console.log("blockchains result:", JSON.stringify(bcRes?.data, null, 2));
        } catch (e2: any) {
            console.log("Also failed:", e2?.message);
        }
    }
}

diagnose().catch(console.error);
