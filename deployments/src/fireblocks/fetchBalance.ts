// fetchBalance.ts
import { Fireblocks, BasePath } from "@fireblocks/ts-sdk";
import * as fs from "fs";
import * as dotenv from "dotenv";
dotenv.config();

const keyPath = process.env.FIREBLOCKS_ADMIN_SECRET_KEY_PATH!;
const rawKey = fs.readFileSync(keyPath, "utf8");
const secretKey = rawKey
    .replace(/\\n/g, "\n") // fix escaped newlines
    .trim();

const fireblocks = new Fireblocks({
    apiKey: process.env.FIREBLOCKS_ADMIN_API_KEY!,
    secretKey: secretKey,
    basePath: BasePath.US,
});

const VAULT_ID = process.env.VAULT_ID!;
const ASSET_ID = "XLM";

async function fetchBalance() {
    console.log(`Fetching balance for vault ${VAULT_ID}, asset ${ASSET_ID}...`);

    const res = await fireblocks.vaults.getVaultAccountAsset({
        vaultAccountId: VAULT_ID,
        assetId: ASSET_ID,
    });

    const asset = res.data as any;

    console.log("\n✅ ===== XLM_TEST Balance =====");
    console.log(`   Vault ID  : ${VAULT_ID}`);
    console.log(`   Asset     : ${ASSET_ID}`);
    console.log(`   Total     : ${asset.total ?? "0"} XLM`);
    console.log(`   Available : ${asset.available ?? "0"} XLM`);
    console.log(`   Pending   : ${asset.pending ?? "0"} XLM`);
    console.log(`   Frozen    : ${asset.frozen ?? "0"} XLM`);
    console.log(`   Locked    : ${asset.lockedAmount ?? "0"} XLM`);
    console.log("==============================\n");

    return asset;
}

fetchBalance().catch(console.error);
