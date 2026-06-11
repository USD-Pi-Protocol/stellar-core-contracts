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
    basePath: BasePath.Sandbox,
});

const VAULT_NAME = "dev-testing";
const ASSET_ID = "XLM_TEST";

async function sleep(ms: number) {
    return new Promise((r) => setTimeout(r, ms));
}

async function findExistingVault(name: string): Promise<{ id: string; name: string } | null> {
    const res = await fireblocks.vaults.getPagedVaultAccounts({ namePrefix: name });
    const accounts = (res.data as any)?.accounts ?? [];

    // namePrefix is a partial match so check for exact name
    const match = accounts.find((v: any) => v.name === name);
    return match ?? null;
}

async function createDevVault() {
    // ── Step 1: Check if vault already exists ─────────────────────────────
    console.log(`Step 1: Checking if vault "${VAULT_NAME}" already exists...`);
    let vault = await findExistingVault(VAULT_NAME);

    if (vault) {
        console.log(`ℹ️  Vault already exists — skipping creation.`);
        console.log(`   ID   : ${vault.id}`);
        console.log(`   Name : ${vault.name}`);
    } else {
        console.log(`   Not found — creating now...`);
        const vaultRes = await fireblocks.vaults.createVaultAccount({
            createVaultAccountRequest: {
                name: VAULT_NAME,
                hiddenOnUI: false,
                autoFuel: false,
            },
        });
        vault = vaultRes.data as any;
        if (vault == null) {
            console.error("Vault is Null");
            return;
        }
        console.log(`✅ Vault created!`);
        console.log(`   ID   : ${vault.id}`);
        console.log(`   Name : ${vault.name}`);
    }

    const VAULT_ID = vault.id;

    // ── Step 2: Add XLM_TEST asset if not already present ─────────────────
    console.log(`\nStep 2: Adding ${ASSET_ID} to vault ${VAULT_ID}...`);
    try {
        const assetRes = await fireblocks.vaults.createVaultAccountAsset({
            vaultAccountId: VAULT_ID,
            assetId: ASSET_ID,
        });
        console.log(`✅ Asset added:`, JSON.stringify(assetRes.data, null, 2));
    } catch (e: any) {
        const code = e?.response?.data?.code;
        if (code === 1006) {
            console.log(`ℹ️  ${ASSET_ID} already exists in vault — skipping.`);
        } else {
            console.error("❌ createVaultAccountAsset failed:", e?.response?.data);
            throw e;
        }
    }

    // ── Step 3: Activate XLM_TEST if not already active ───────────────────
    console.log(`\nStep 3: Activating ${ASSET_ID}...`);
    try {
        const activateRes = await fireblocks.vaults.activateAssetForVaultAccount({
            vaultAccountId: VAULT_ID,
            assetId: ASSET_ID,
        });
        console.log(`✅ Activated:`, JSON.stringify(activateRes.data, null, 2));
        console.log("⏳ Waiting 6s for on-chain activation...");
        await sleep(6000);
    } catch (e: any) {
        const code = e?.response?.data?.code;
        const status = e?.response?.statusCode;
        if (code === 1006 || status === 409) {
            console.log(`ℹ️  ${ASSET_ID} already active — skipping.`);
        } else {
            console.error("❌ activateAssetForVaultAccount failed:", e?.response?.data);
            throw e;
        }
    }

    // ── Step 4: Fetch deposit address ─────────────────────────────────────
    console.log(`\nStep 4: Fetching Stellar address...`);
    const addrRes = await fireblocks.vaults.getVaultAccountAssetAddressesPaginated({
        vaultAccountId: VAULT_ID,
        assetId: ASSET_ID,
    });

    const addresses = (addrRes.data as any)?.addresses ?? [];
    if (addresses.length === 0) {
        console.error("❌ No address yet — try running again in 10s.");
        return;
    }

    const stellarAddress = addresses[0].address;

    console.log("\n✅ ===== Dev Testing Vault Ready =====");
    console.log(`   Vault ID : ${VAULT_ID}`);
    console.log(`   Name     : ${VAULT_NAME}`);
    console.log(`   Asset    : ${ASSET_ID}`);
    console.log(`   Address  : ${stellarAddress}`);
    console.log("=====================================\n");

    // ── Step 5: Update .env only if values changed ─────────────────────────
    const envContent = fs.readFileSync(".env", "utf8");
    const alreadySaved =
        envContent.includes(`VAULT_ID=${VAULT_ID}`) &&
        envContent.includes(`STELLAR_ADDRESS=${stellarAddress}`);

    if (alreadySaved) {
        console.log("ℹ️  .env already up to date — no changes made.");
    } else {
        // Remove old VAULT_ID / STELLAR_ADDRESS lines if present, then append fresh
        const cleaned = envContent
            .split("\n")
            .filter(
                (line) =>
                    !line.startsWith("VAULT_ID=") &&
                    !line.startsWith("STELLAR_ADDRESS=") &&
                    !line.startsWith("# Dev Testing Vault")
            )
            .join("\n");

        const updated =
            cleaned +
            `\n# Dev Testing Vault\nVAULT_ID=${VAULT_ID}\nSTELLAR_ADDRESS=${stellarAddress}\n`;
        fs.writeFileSync(".env", updated);
        console.log("✅ .env updated with VAULT_ID and STELLAR_ADDRESS.");
    }

    return { vaultId: VAULT_ID, stellarAddress };
}

createDevVault().catch(console.error);
