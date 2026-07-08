// fireblocksClient.ts
import { Fireblocks, BasePath } from "@fireblocks/ts-sdk";
import * as fs from "fs";
import * as dotenv from "dotenv";
dotenv.config();

function normalizeKey(path: string): string {
    return fs
        .readFileSync(path, "utf8")
        .replace(/\r\n/g, "\n") // Windows line endings → Unix
        .replace(/\\n/g, "\n") // escaped \n → real newline
        .trim();
}

// ── Admin Client ───────────────────────────────────────────────────────────
// Role: Non-signing Admin
// Used for: create vault, add asset, activate asset
// ──────────────────────────────────────────────────────────────────────────
const adminKeyPath = process.env.FIREBLOCKS_ADMIN_SECRET_KEY_PATH;
if (!adminKeyPath) {
    throw new Error("FIREBLOCKS_ADMIN_SECRET_KEY_PATH env variable is not set");
}

process.env.FIREBLOCKS_API_KEY = process.env.FIREBLOCKS_ADMIN_API_KEY!;
process.env.FIREBLOCKS_SECRET_KEY = normalizeKey(adminKeyPath);
process.env.FIREBLOCKS_BASE_PATH = BasePath.US;

export const fireblocksAdmin = new Fireblocks();

// ── Signer Client ──────────────────────────────────────────────────────────
// Role: Embedded Wallet Signer
// Used for: sign and submit transactions
// ──────────────────────────────────────────────────────────────────────────
// process.env.FIREBLOCKS_API_KEY = process.env.FIREBLOCKS_SIGNER_API_KEY!;
// process.env.FIREBLOCKS_SECRET_KEY = normalizeKey(process.env.FIREBLOCKS_SIGNER_SECRET_KEY_PATH!);
// process.env.FIREBLOCKS_BASE_PATH = BasePath.US;

// export const fireblocksSign = new Fireblocks();

// ── Read-only Client ───────────────────────────────────────────────────────
// Role: Any role (uses admin key by default)
// Used for: fetch balances, get addresses, list vaults
// ──────────────────────────────────────────────────────────────────────────
// process.env.FIREBLOCKS_API_KEY = process.env.FIREBLOCKS_API_KEY!;
// process.env.FIREBLOCKS_SECRET_KEY = normalizeKey(process.env.FIREBLOCKS_SECRET_KEY_PATH!);
// process.env.FIREBLOCKS_BASE_PATH = BasePath.US;

// export const fireblocks = new Fireblocks();
