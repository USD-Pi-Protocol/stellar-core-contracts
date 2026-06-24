/**
 * fetchAndMaintainTtl.ts
 */

import * as StellarSdk from "@stellar/stellar-sdk";
import {rpc} from "@stellar/stellar-sdk";

const WARNING_LEDGERS = 50_000;    // ~3 months — warn below this

interface WasmTtlStatus {
    wasmHash:     string;
    found:        boolean;
    currentLedger: number;
    expiresAt:    number;
    daysLeft:     number;
    needsExtend:  boolean;
}

// ── Step 1: Fetch WASM hash from contract instance ───────────────────────────
export async function fetchWasmHash(
    rpc: rpc.Server,
    contractAddress: string
): Promise<string> {

    if (!contractAddress) {
        return "";
    }

    try {
        // Fetch the contract instance ledger entry
        const instanceKey = StellarSdk.xdr.LedgerKey.contractData(
            new StellarSdk.xdr.LedgerKeyContractData({
                contract:   new StellarSdk.Address(contractAddress).toScAddress(),
                key:        StellarSdk.xdr.ScVal.scvLedgerKeyContractInstance(),
                durability: StellarSdk.xdr.ContractDataDurability.persistent(),
            })
        );

        const result = await rpc.getLedgerEntries(instanceKey);
        const entry  = result.entries[0];

        if (!entry) {
            return "";
        }

        const contractData = entry.val.contractData();
        return contractData
            .val()
            .instance()
            .executable()
            .wasmHash()
            .toString("hex");

    } catch (e: any) {
        return "";
    }
}

// ── Step 2: Check TTL for a WASM hash entry ───────────────────────────────────
export async function checkWasmTtl(rpc: rpc.Server, wasmHash: string): Promise<WasmTtlStatus> {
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
                wasmHash,
                found:         false,
                currentLedger,
                expiresAt:     0,
                daysLeft:      0,
                needsExtend:   true,
            };
        }

        const expiresAt  = entry.liveUntilLedgerSeq!;
        const remaining  = expiresAt - currentLedger;
        const daysLeft   = (remaining * 5) / 86400;

        return {
            wasmHash,
            found:         true,
            currentLedger,
            expiresAt,
            daysLeft,
            needsExtend:   remaining < WARNING_LEDGERS,
        };

    } catch (e: any) {
        return {
            wasmHash,
            found:        false,
            currentLedger: 0,
            expiresAt:    0,
            daysLeft:     0,
            needsExtend:  true,
        };
    }
}
