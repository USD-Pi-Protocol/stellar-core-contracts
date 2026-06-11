import fs from "fs";
import path from "path";
import { Address, rpc, scValToNative, xdr } from "@stellar/stellar-sdk";
import { Config } from "./config";
import { Repository } from "./db";
import { keyXdr, vecKey, wasmKey } from "./ledger-keys";
import { LifecycleStatus, StorageKind } from "./types";
import { errorMessage } from "./log";

export async function ingestLedgers(config: Config, repo: Repository, fromLedger?: number, continuous = false): Promise<void> {
    const server = new rpc.Server(config.rpcUrl);
    const coverage = await repo.coverage(config.network);
    let next = fromLedger ?? Number(coverage.lastProcessedLedger || config.ledgerStart || 0);
    if (!next) throw new Error("No ledger start configured. Pass --from-ledger or set LEDGER_START.");
    if (!fromLedger && coverage.lastProcessedLedger) next++;

    try {
        do {
            if (continuous) {
                const latest = (await server.getLatestLedger()).sequence;
                if (next > latest) {
                    await sleep(5000);
                    continue;
                }
            }
            const response = await server.getLedgers({ startLedger: next, pagination: { limit: config.ledgerPageSize } });
            if (response.oldestLedger > next) {
                await repo.recordGap(config.network, next, response.oldestLedger - 1, "RPC/data-lake history does not contain requested ledgers");
                throw new Error(`Ledger history gap: requested ${next}, oldest available is ${response.oldestLedger}`);
            }
            if (!response.ledgers.length) {
                if (!continuous) return;
                await sleep(5000);
                continue;
            }
            for (const ledger of response.ledgers) {
                if (ledger.sequence !== next) {
                    await repo.recordGap(config.network, next, ledger.sequence - 1, "Non-contiguous getLedgers response");
                    throw new Error(`Non-contiguous ledger stream: expected ${next}, received ${ledger.sequence}`);
                }
                await ingestLedger(config, repo, ledger.metadataXdr, ledger.sequence, response.latestLedger,
                    fromLedger || config.ledgerStart);
                next++;
            }
            if (!continuous && next > response.latestLedger) return;
        } while (true);
    } catch (error: any) {
        await repo.recordIngestionFailure(config.network, errorMessage(error));
        throw error;
    }
}

export async function ingestLedger(
    config: Config, repo: Repository, meta: xdr.LedgerCloseMeta, ledger: number, latest: number, earliest?: number,
): Promise<void> {
    const contracts = new Map((await repo.listContracts(config.network)).map(item => [item.contractId, item.name]));
    const changes = collectFinalChanges(meta);
    await repo.transaction(async client => {
        for (const change of changes.values()) {
            const decoded = describeKey(change.key);
            if (!decoded || !contracts.has(decoded.contractId) || !change.entry) continue;
            for (const discovered of contractAddressesIn(decodeEntryValue(change.entry))) {
                if (contracts.has(discovered)) continue;
                const name = `DiscoveredContract-${discovered.slice(0, 8)}`;
                await client.query(
                    `INSERT INTO contracts(network,contract_id,name,source,deployment_ledger,last_observed_ledger)
                     VALUES($1,$2,$3,'ledger-state',$4,$4)
                     ON CONFLICT(network,contract_id) DO UPDATE SET
                       deployment_ledger=COALESCE(contracts.deployment_ledger,$4),
                       last_observed_ledger=$4,updated_at=now()`,
                    [config.network, discovered, name, ledger],
                );
                await repo.enqueueEventBackfill(
                    config.network, discovered, config.ledgerStart || ledger, ledger, client,
                );
                contracts.set(discovered, name);
            }
        }
        for (const change of changes.values()) {
            const decoded = describeKey(change.key);
            if (!decoded || decoded.storageKind !== "instance" || !contracts.has(decoded.contractId) || !change.entry) continue;
            const code = referencedWasmKey(change.entry);
            if (!code) continue;
            const codeChange = changes.get(keyXdr(code));
            await repo.recordLedgerKeyChange({
                network: config.network, ledger, contractId: decoded.contractId,
                contractName: contracts.get(decoded.contractId)!, storageKind: "wasm",
                keyType: "ContractCode", ledgerKeyXdr: keyXdr(code),
                lifecycleStatus: codeChange?.lifecycleStatus || "live",
                ledgerEntryXdr: codeChange?.entry?.toXDR("base64"),
            }, client);
        }
        for (const change of changes.values()) {
            if (change.key.switch() !== xdr.LedgerEntryType.contractCode()) continue;
            const existing = await client.query(
                `SELECT contract_id,contract_name FROM storage_keys
                 WHERE network=$1 AND storage_kind='wasm' AND ledger_key_xdr=$2`,
                [config.network, keyXdr(change.key)],
            );
            for (const row of existing.rows) {
                await repo.recordLedgerKeyChange({
                    network: config.network, ledger, contractId: row.contract_id,
                    contractName: row.contract_name, storageKind: "wasm", keyType: "ContractCode",
                    ledgerKeyXdr: keyXdr(change.key), lifecycleStatus: change.lifecycleStatus,
                    ledgerEntryXdr: change.entry?.toXDR("base64"),
                }, client);
            }
        }
        for (const change of changes.values()) {
            const decoded = describeKey(change.key);
            if (!decoded || !contracts.has(decoded.contractId)) continue;
            await repo.recordLedgerKeyChange({
                network: config.network, ledger, contractId: decoded.contractId,
                contractName: contracts.get(decoded.contractId)!, storageKind: decoded.storageKind,
                keyType: decoded.keyType, ledgerKeyXdr: keyXdr(change.key),
                lifecycleStatus: change.lifecycleStatus, ledgerEntryXdr: change.entry?.toXDR("base64"),
                decodedValue: change.entry ? decodeEntryValue(change.entry) : undefined,
            }, client);
        }
        await repo.markLedgerProcessed(config.network, ledger, latest, earliest,
            ledger >= latest, client);
    });
}

export function referencedWasmKey(entry: xdr.LedgerEntry): xdr.LedgerKey | undefined {
    try {
        const data = entry.data();
        if (data.switch() !== xdr.LedgerEntryType.contractData()) return undefined;
        const value = data.contractData().val();
        if (value.switch() !== xdr.ScValType.scvLedgerKeyContractInstance()) return undefined;
        const executable = value.instance().executable();
        if (executable.switch().name !== "contractExecutableWasm") return undefined;
        return wasmKey(executable.wasmHash());
    } catch (_) { return undefined; }
}

type FinalChange = { key: xdr.LedgerKey; entry?: xdr.LedgerEntry; lifecycleStatus: LifecycleStatus };

export function collectFinalChanges(meta: xdr.LedgerCloseMeta): Map<string, FinalChange> {
    const result = new Map<string, FinalChange>();
    const seen = new WeakSet<object>();
    const visit = (value: any) => {
        if (!value || typeof value !== "object" || Buffer.isBuffer(value) || seen.has(value)) return;
        seen.add(value);
        if (isLedgerEntryChange(value)) {
            const parsed = parseChange(value);
            if (parsed) result.set(keyXdr(parsed.key), parsed);
            return;
        }
        if (Array.isArray(value)) value.forEach(visit);
        else Object.values(value).forEach(visit);
    };
    visit(meta);
    const version: any = meta.value();
    for (const key of version.evictedKeys?.() || []) {
        result.set(keyXdr(key), { key, lifecycleStatus: "archived" });
    }
    return result;
}

function isLedgerEntryChange(value: any): boolean {
    try { return typeof value.switch === "function" && String(value.switch().name).startsWith("ledgerEntry"); }
    catch (_) { return false; }
}

function parseChange(change: any): FinalChange | undefined {
    const name = String(change.switch().name);
    if (name === "ledgerEntryState") return undefined;
    if (name === "ledgerEntryRemoved") {
        const key: xdr.LedgerKey = change.removed();
        if (!isSupportedLedgerKey(key)) return undefined;
        return { key, lifecycleStatus: "deleted" };
    }
    const entry: xdr.LedgerEntry | undefined = name === "ledgerEntryCreated"
        ? change.created()
        : name === "ledgerEntryUpdated"
            ? change.updated()
            : undefined;
    if (!entry) return undefined;
    if (!isSupportedLedgerEntry(entry)) return undefined;
    return { key: ledgerKeyFromEntry(entry), entry, lifecycleStatus: "live" };
}

function isSupportedLedgerEntry(entry: xdr.LedgerEntry): boolean {
    const type = entry.data().switch();
    return type === xdr.LedgerEntryType.contractData() || type === xdr.LedgerEntryType.contractCode();
}

function isSupportedLedgerKey(key: xdr.LedgerKey): boolean {
    const type = key.switch();
    return type === xdr.LedgerEntryType.contractData() || type === xdr.LedgerEntryType.contractCode();
}

export function ledgerKeyFromEntry(entry: xdr.LedgerEntry): xdr.LedgerKey {
    const data = entry.data();
    if (data.switch() === xdr.LedgerEntryType.contractData()) {
        const item = data.contractData();
        return xdr.LedgerKey.contractData(new xdr.LedgerKeyContractData({
            contract: item.contract(), key: item.key(), durability: item.durability(),
        }));
    }
    if (data.switch() === xdr.LedgerEntryType.contractCode()) {
        return xdr.LedgerKey.contractCode(new xdr.LedgerKeyContractCode({ hash: data.contractCode().hash() }));
    }
    throw new Error(`Unsupported authoritative ledger entry type: ${data.switch().name}`);
}

function describeKey(key: xdr.LedgerKey): {contractId: string; storageKind: StorageKind; keyType: string} | undefined {
    if (key.switch() !== xdr.LedgerEntryType.contractData()) return undefined;
    const data = key.contractData();
    if (data.durability() === xdr.ContractDataDurability.temporary()) return undefined;
    const contractId = Address.fromScAddress(data.contract()).toString();
    if (data.key().switch() === xdr.ScValType.scvLedgerKeyContractInstance()) {
        return { contractId, storageKind: "instance", keyType: "ContractInstance" };
    }
    return { contractId, storageKind: "persistent", keyType: keyType(data.key()) };
}

function keyType(key: xdr.ScVal): string {
    try {
        const native = scValToNative(key);
        if (Array.isArray(native) && native.length) return String(native[0]);
        return typeof native === "string" ? native : key.switch().name;
    } catch (_) { return key.switch().name; }
}

function decodeEntryValue(entry: xdr.LedgerEntry): unknown {
    try {
        const data = entry.data();
        if (data.switch() === xdr.LedgerEntryType.contractData()) return scValToNative(data.contractData().val());
    } catch (_) {}
    return undefined;
}

export function contractAddressesIn(value: unknown): string[] {
    const result = new Set<string>();
    const visit = (candidate: unknown) => {
        if (typeof candidate === "string" && candidate.startsWith("C")) {
            try {
                const address = new Address(candidate);
                if (address.toString().startsWith("C")) result.add(address.toString());
            } catch (_) {}
        } else if (Array.isArray(candidate)) {
            candidate.forEach(visit);
        } else if (candidate && typeof candidate === "object") {
            Object.values(candidate as Record<string, unknown>).forEach(visit);
        }
    };
    visit(value);
    return [...result];
}

export async function importSnapshot(config: Config, repo: Repository): Promise<number> {
    const reportPath = path.join(process.cwd(), "PROTOCOL_STATE_SNAPSHOT", "MASTER_STATE_REPORT.json");
    if (!fs.existsSync(reportPath)) throw new Error(`Snapshot not found: ${reportPath}`);
    const report = JSON.parse(fs.readFileSync(reportPath, "utf8"));
    let imported = 0;
    for (const [contractName, rawContract] of Object.entries(report.contracts || {})) {
        const contract = rawContract as any;
        if (!contract.address) continue;
        await repo.upsertContract(config.network, contract.address, contractName, "snapshot");
        for (const name of Object.keys(contract.persistentKeys || {})) {
            const derived = snapshotKey(contract.address, name);
            if (!derived) continue;
            await repo.upsertStorageKey({
                network: config.network, contractId: contract.address, contractName,
                storageKind: "persistent", keyType: derived.keyType, nativeKey: derived.nativeKey,
                ledgerKeyXdr: keyXdr(derived.key), provenance: "snapshot", lifecycleStatus: "live",
            });
            imported++;
        }
    }
    return imported;
}

export function snapshotKey(contractId: string, name: string): {keyType: string; nativeKey: Record<string, unknown>; key: xdr.LedgerKey} | undefined {
    const numeric = /^(NftMetaData|Owner|StakingData|AssetDeposits|Asset)_(\d+)$/.exec(name);
    if (numeric) {
        const id = Number(numeric[2]);
        const value = numeric[1] === "NftMetaData" || numeric[1] === "Owner"
            ? xdr.ScVal.scvU32(id) : xdr.ScVal.scvU64(xdr.Uint64.fromString(String(id)));
        return { keyType: numeric[1], nativeKey: { id }, key: vecKey(contractId, numeric[1], [value]) };
    }
    const balance = /^Balance_(G[A-Z0-9]+)$/.exec(name);
    if (balance) return { keyType: "Balance", nativeKey: { account: balance[1] }, key: vecKey(contractId, "Balance", [new Address(balance[1]).toScVal()]) };
    const role = /^RoleUser_(.+)_(G[A-Z0-9]+)$/.exec(name);
    if (role) return {
        keyType: "RoleUser", nativeKey: { role: role[1], account: role[2] },
        key: vecKey(contractId, "RoleUser", [xdr.ScVal.scvString(role[1]), new Address(role[2]).toScVal()]),
    };
    return undefined;
}

const sleep = (ms: number) => new Promise(resolve => setTimeout(resolve, ms));
