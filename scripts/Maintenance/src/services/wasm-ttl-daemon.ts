import * as StellarSdk from "@stellar/stellar-sdk";
import * as dotenv from "dotenv";
import * as fs from "fs";
import * as path from "path";

dotenv.config();

// ── Config ────────────────────────────────────────────────────────────────────
const NETWORK = (process.env.NETWORK ?? "testnet") as "mainnet" | "testnet";
const TAG     = process.env.TAG ?? "indexing";
const RPC_URL = process.env.RPC_URL ?? (NETWORK === "mainnet"
    ? "https://soroban-rpc.mainnet.stellar.org"
    : "https://soroban-testnet.stellar.org");
const NETWORK_PHRASE = NETWORK === "mainnet"
    ? StellarSdk.Networks.PUBLIC
    : StellarSdk.Networks.TESTNET;

const rpc = new StellarSdk.rpc.Server(RPC_URL);

const EXTEND_TO       = Number(process.env.TTL_EXTEND_TO || 500000);
const WARNING_LEDGERS = Number(process.env.TTL_WARNING_LEDGERS || 50000);
const INTERVAL_MS     = Number(process.env.TTL_INTERVAL_HOURS || 12) * 60 * 60 * 1000;

// ── Types ─────────────────────────────────────────────────────────────────────
interface WasmTtlStatus {
    wasmHash:     string;
    contracts:    string[];    
    found:        boolean;
    currentLedger: number;
    expiresAt:    number;
    daysLeft:     number;
    needsExtend:  boolean;
}

// ── Load Contracts from deployments.json ──────────────────────────────────────
function getDynamicContracts(): Record<string, string[]> {
    const wasmToContracts = new Map<string, string[]>();
    
    // In src/services, we need to go up two directories to reach scripts/Maintenance
    const deploymentsPath = process.env.DEPLOYMENT_FILE_PATH || path.join(__dirname, "..", "..", "deployments.json");
    if (!fs.existsSync(deploymentsPath)) {
        console.warn(`[WASM-TTL] [Warning] deployments file not found at ${deploymentsPath}`);
        return {};
    }

    const data = JSON.parse(fs.readFileSync(deploymentsPath, "utf-8"));
    const deployments = data.deployments || {};
    
    const envData = deployments[TAG];
    if (!envData) return {};

    const networkData = envData[NETWORK];
    if (!networkData) return {};

    for (const [contractName, contractData] of Object.entries(networkData)) {
        const hash = (contractData as any).wasmCodeHash;
        if (hash) {
            const existing = wasmToContracts.get(hash) ?? [];
            wasmToContracts.set(hash, [...existing, contractName]);
        }
    }

    const result: Record<string, string[]> = {};
    for (const [hash, names] of wasmToContracts.entries()) {
        result[hash] = names;
    }
    return result;
}

// ── Service Logic ─────────────────────────────────────────────────────────────
async function checkWasmTtl(wasmHash: string, contracts: string[]): Promise<WasmTtlStatus> {
    const ledgerKey = StellarSdk.xdr.LedgerKey.contractCode(
        new StellarSdk.xdr.LedgerKeyContractCode({
            hash: Buffer.from(wasmHash, "hex"),
        })
    );

    try {
        const result        = await rpc.getLedgerEntries(ledgerKey);
        const entry         = result.entries[0];
        const currentLedger = result.latestLedger;

        if (!entry) {
            return {
                wasmHash, contracts, found: false, currentLedger,
                expiresAt: 0, daysLeft: 0, needsExtend: true,
            };
        }

        const expiresAt = entry.liveUntilLedgerSeq!;
        const remaining = expiresAt - currentLedger;
        const daysLeft  = (remaining * 5) / 86400;

        return {
            wasmHash, contracts, found: true, currentLedger,
            expiresAt, daysLeft, needsExtend: remaining < WARNING_LEDGERS,
        };
    } catch (e: any) {
        return {
            wasmHash, contracts, found: false, currentLedger: 0,
            expiresAt: 0, daysLeft: 0, needsExtend: true,
        };
    }
}

async function extendWasmTtl(wasmHash: string, keypair: StellarSdk.Keypair): Promise<string> {
    const account   = await rpc.getAccount(keypair.publicKey());
    const ledgerKey = StellarSdk.xdr.LedgerKey.contractCode(
        new StellarSdk.xdr.LedgerKeyContractCode({
            hash: Buffer.from(wasmHash, "hex"),
        })
    );

    const tx = new StellarSdk.TransactionBuilder(account, {
        fee:               process.env.TX_FEE || "100000",
        networkPassphrase: NETWORK_PHRASE,
    })
        .addOperation(
            StellarSdk.Operation.extendFootprintTtl({ extendTo: EXTEND_TO })
        )
        .setSorobanData(
            new StellarSdk.SorobanDataBuilder().setReadOnly([ledgerKey]).build()
        )
        .setTimeout(30)
        .build();

    const sim = await rpc.simulateTransaction(tx);
    if (StellarSdk.rpc.Api.isSimulationError(sim)) throw new Error(`Simulation failed: ${sim.error}`);

    const assembled = StellarSdk.rpc.assembleTransaction(tx, sim).build();
    assembled.sign(keypair);

    const result = await rpc.sendTransaction(assembled);
    await waitForConfirmation(result.hash);
    return result.hash;
}

async function waitForConfirmation(hash: string): Promise<void> {
    for (let i = 0; i < 30; i++) {
        await new Promise(r => setTimeout(r, 2000));
        const result = await rpc.getTransaction(hash);
        if (result.status === StellarSdk.rpc.Api.GetTransactionStatus.SUCCESS) return;
        if (result.status === StellarSdk.rpc.Api.GetTransactionStatus.FAILED) throw new Error("Transaction failed");
    }
    throw new Error("Confirmation timeout");
}

function truncate(s: string, n = 16): string {
    return s.length > n ? s.slice(0, n) + "..." : s;
}

// ── Background Daemon ─────────────────────────────────────────────────────────
async function runCycle() {
    console.log(`\n[WASM-TTL] Cycle Started — ${new Date().toISOString()}`);

    const wasmMap = getDynamicContracts();
    const uniqueHashes = Object.keys(wasmMap);
    
    if (uniqueHashes.length === 0) {
        console.log("[WASM-TTL] No contracts found for the current configuration.");
        return;
    }

    const ttlStatuses = await Promise.all(
        Object.entries(wasmMap).map(([hash, contracts]) => checkWasmTtl(hash, contracts))
    );

    const needExtend = ttlStatuses.filter(s => s.needsExtend);
    
    if (needExtend.length === 0) {
        console.log(`[WASM-TTL] ✅ Checked ${ttlStatuses.length} WASM hashes. All have sufficient TTL.`);
        return;
    }

    const secret = process.env.SOURCE_SECRET;
    if (!secret) {
        console.error("[WASM-TTL] ❌ SOURCE_SECRET is not set in .env. Cannot sign extensions.");
        return;
    }
    const keypair = StellarSdk.Keypair.fromSecret(secret);

    for (const s of needExtend) {
        const label = truncate(s.contracts.join(", "), 32);
        try {
            console.log(`[WASM-TTL] Extending: ${label} (${s.found ? s.daysLeft.toFixed(0) + ' days left' : 'EVICTED'})`);
            const txHash = await extendWasmTtl(s.wasmHash, keypair);
            console.log(`[WASM-TTL]   ✅ Extended → ${txHash}`);
        } catch (e: any) {
            console.error(`[WASM-TTL]   ❌ Failed to extend ${s.wasmHash}: ${e.message}`);
        }
    }
}

async function main() {
    console.log(`\n============================================================`);
    console.log(` WASM TTL BACKGROUND SERVICE INITIALIZED`);
    console.log(` Network: ${NETWORK.toUpperCase()} [${TAG}]`);
    console.log(` Interval: Every ${INTERVAL_MS / 3600000} hours`);
    console.log(` Extend To: ${EXTEND_TO} ledgers`);
    console.log(` Warning Threshold: ${WARNING_LEDGERS} ledgers`);
    console.log(`============================================================\n`);

    do {
        try {
            await runCycle();
        } catch (error: any) {
            console.error("[WASM-TTL] ❌ Cycle failed:", error.message);
        }
        console.log(`[WASM-TTL] Sleeping for ${INTERVAL_MS / 3600000} hours...\n`);
        await new Promise(resolve => setTimeout(resolve, INTERVAL_MS));
    } while (true);
}

main().catch(error => {
    console.error("[WASM-TTL] ❌ Fatal daemon error:", error);
    process.exitCode = 1;
});
