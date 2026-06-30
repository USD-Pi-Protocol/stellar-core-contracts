import { Fireblocks, BasePath } from "@fireblocks/ts-sdk";
import * as fs from "fs";
import * as dotenv from "dotenv";
dotenv.config();

async function debugAuth() {
    const keyPath = process.env.FIREBLOCKS_ADMIN_SECRET_KEY_PATH!;
    const apiKey = process.env.FIREBLOCKS_ADMIN_API_KEY!;

    // ── 1. Read raw key and inspect it ────────────────────────────────────
    const rawKey = fs.readFileSync(keyPath, "utf8");

    console.log("=== Key Diagnostics ===");
    console.log("API Key UUID     :", apiKey);
    console.log("Key file path    :", keyPath);
    console.log("Raw key length   :", rawKey.length);
    console.log("Starts correctly :", rawKey.trimStart().startsWith("-----BEGIN"));
    console.log("Ends correctly   :", rawKey.trimEnd().endsWith("-----"));
    console.log("Has literal \\\\n  :", rawKey.includes("\\n"));
    console.log("Has real newlines:", rawKey.includes("\n"));
    console.log("Line count       :", rawKey.split("\n").length);
    console.log("\nFirst 80 chars   :", JSON.stringify(rawKey.substring(0, 80)));
    console.log("Last  80 chars   :", JSON.stringify(rawKey.substring(rawKey.length - 80)));

    // ── 2. Normalize and attempt a simple API call ────────────────────────
    const secretKey = rawKey
        .replace(/\\n/g, "\n") // fix escaped newlines
        .trim(); // remove leading/trailing whitespace

    console.log("\n=== After Normalization ===");
    console.log("Normalized length:", secretKey.length);
    console.log("First 80 chars   :", JSON.stringify(secretKey.substring(0, 80)));

    // ── 3. Try both init styles ───────────────────────────────────────────

    // Style A: via env vars
    console.log("\n=== Trying Style A: env vars ===");
    try {
        process.env.FIREBLOCKS_API_KEY = apiKey;
        process.env.FIREBLOCKS_SECRET_KEY = secretKey;
        process.env.FIREBLOCKS_BASE_PATH = BasePath.Sandbox;

        const fbA = new Fireblocks();
        const resA = await fbA.vaults.getPagedVaultAccounts({});
        const countA = (resA.data as any)?.accounts?.length ?? 0;
        console.log(`✅ Style A works! Vault count: ${countA}`);
    } catch (e: any) {
        console.log("❌ Style A failed:", e?.response?.data ?? e?.message);
    }

    // Style B: direct constructor params
    console.log("\n=== Trying Style B: direct params ===");
    try {
        const fbB = new Fireblocks({
            apiKey,
            secretKey,
            basePath: BasePath.Sandbox,
        });
        const resB = await fbB.vaults.getPagedVaultAccounts({});
        const countB = (resB.data as any)?.accounts?.length ?? 0;
        console.log(`✅ Style B works! Vault count: ${countB}`);
    } catch (e: any) {
        console.log("❌ Style B failed:", e?.response?.data ?? e?.message);
    }
}

debugAuth();
