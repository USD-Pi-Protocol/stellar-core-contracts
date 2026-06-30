import { Keypair, Operation, rpc, SorobanDataBuilder, TransactionBuilder, xdr } from "@stellar/stellar-sdk";
import { Config } from "../config/config";
import { Repository } from "../db/db";
import { parseKey } from "../utils/ledger-keys";
import { extendToFor, thresholdFor } from "../config/policy";
import { AuditStatus, IndexedKey, KeyObservation } from "../utils/types";

export class MaintenanceService {
    private readonly server: rpc.Server;
    constructor(private config: Config, private repo: Repository) { this.server = new rpc.Server(config.rpcUrl); }

    async audit(): Promise<string> {
        const latest = (await this.server.getLatestLedger()).sequence;
        await this.repo.assertMaintenanceAllowed(this.config.network, latest, this.config.maxIngestionLag);
        const runId = await this.repo.createRun(this.config.network, "audit");
        const keys = await this.repo.listAuditableKeys(this.config.network);
        const summary = counts(keys.length);
        for (const batch of chunks(keys, 100)) {
            const observations = await this.observe(batch, latest);
            for (const observation of observations) {
                await this.repo.recordObservation(runId, observation);
                summary[observation.status]++;
            }
        }
        const status = summary.error ? "failed" : "completed";
        await this.repo.finishRun(runId, status, latest, summary);
        if (status !== "completed") throw new Error(`Audit ${runId} incomplete: ${JSON.stringify(summary)}`);
        return runId;
    }

    async apply(auditRunId: string): Promise<string> {
        if (!this.config.sourceSecret) throw new Error("SOURCE_SECRET is required for apply");
        const latest = (await this.server.getLatestLedger()).sequence;
        await this.repo.assertMaintenanceAllowed(this.config.network, latest, this.config.maxIngestionLag);
        const keys = await this.repo.getApprovedAudit(auditRunId, this.config.network);
        const runId = await this.repo.createRun(this.config.network, "apply", auditRunId);
        const summary = { discovered: keys.length, restored: 0, extended: 0, verified: 0, failures: 0 };
        if (!keys.length) {
            await this.repo.finishRun(runId, "completed", latest, summary);
            return runId;
        }

        const actionable: Array<{key: IndexedKey; action: "restore_and_extend" | "extend"}> = [];
        for (const key of keys) {
            const observation = (await this.observe([key], latest))[0];
            if (observation.status === "safe" || observation.status === "missing") {
                await this.repo.recordAction(runId, key.id, "none", "skipped");
                summary.verified++;
            } else if (observation.status === "error") {
                summary.failures++;
                await this.repo.recordAction(runId, key.id, "unknown", "failed", undefined, observation.error);
            } else {
                actionable.push({ key, action: observation.status === "archived" ? "restore_and_extend" : "extend" });
            }
        }
        for (const group of groupActions(actionable)) {
            for (const batch of chunks(group.items, this.config.batchSize)) {
                await this.applyBatch(runId, batch, group.action, summary);
            }
        }
        await this.repo.finishRun(runId, summary.failures ? "failed" : "completed", latest, summary);
        if (summary.failures) throw new Error(`Apply ${runId} completed with failures: ${summary.failures}`);
        return runId;
    }

    async verify(parentRunId: string): Promise<string> {
        const latest = (await this.server.getLatestLedger()).sequence;
        await this.repo.assertMaintenanceAllowed(this.config.network, latest, this.config.maxIngestionLag);
        const runId = await this.repo.createRun(this.config.network, "verify", parentRunId);
        const keys = await this.repo.listAuditableKeys(this.config.network);
        const summary = counts(keys.length);
        
        const parentItems = await this.repo.pool.query(
            `SELECT storage_key_id, action, transaction_hash FROM maintenance_items WHERE run_id = $1 AND action IS NOT NULL AND action <> 'none'`,
            [parentRunId]
        );
        const parentActions = new Map<string, { action: string; transaction_hash: string | null }>(
            parentItems.rows.map((row: any) => [row.storage_key_id, { action: row.action, transaction_hash: row.transaction_hash }])
        );

        for (const batch of chunks(keys, 100)) {
            for (const observation of await this.observe(batch, latest)) {
                const parentAction = parentActions.get(observation.keyId);
                if (parentAction) {
                    const status = observation.status === "safe" ? "verified" : "failed";
                    await this.repo.recordAction(runId, observation.keyId, parentAction.action, status, parentAction.transaction_hash || undefined, observation.error || undefined, observation.liveUntilLedger);
                } else {
                    await this.repo.recordObservation(runId, observation);
                }
                summary[observation.status]++;
            }
        }
        const status = summary.needs_extension || summary.archived || summary.error ? "failed" : "completed";
        await this.repo.finishRun(runId, status, latest, summary);
        if (status !== "completed") throw new Error(`Verification ${runId} failed: ${JSON.stringify(summary)}`);
        return runId;
    }

    private async observe(keys: IndexedKey[], latest: number): Promise<KeyObservation[]> {
        const result = new Map<string, any>();
        try {
            const response = await this.server.getLedgerEntries(...keys.map(key => parseKey(key.ledgerKeyXdr)));
            response.entries.forEach(entry => result.set(entry.key.toXDR("base64"), entry));
        } catch (error: any) {
            return keys.map(key => ({ keyId: key.id, status: "error", liveUntilLedger: null, remainingLedgers: null, error: error.message }));
        }
        return keys.map(key => {
            const entry = result.get(key.ledgerKeyXdr);
            if (!entry) return { keyId: key.id, status: key.active ? "archived" : "missing", liveUntilLedger: null, remainingLedgers: null };
            const liveUntil = Number(entry.liveUntilLedgerSeq || 0);
            if (liveUntil === 0) return { keyId: key.id, status: "safe", liveUntilLedger: null, remainingLedgers: null };
            const remaining = liveUntil - latest;
            const status: AuditStatus = remaining < thresholdFor(key.storageKind) ? "needs_extension" : "safe";
            return { keyId: key.id, status, liveUntilLedger: liveUntil, remainingLedgers: remaining };
        });
    }

    async plan(): Promise<Record<string, unknown>> {
        const latest = (await this.server.getLatestLedger()).sequence;
        await this.repo.assertMaintenanceAllowed(this.config.network, latest, this.config.maxIngestionLag);
        const keys = await this.repo.listAuditableKeys(this.config.network);
        const summary = counts(keys.length);
        const items: Array<Record<string, unknown>> = [];
        for (const batch of chunks(keys, 100)) {
            for (const observation of await this.observe(batch, latest)) {
                summary[observation.status]++;
                if (observation.status !== "safe" && observation.status !== "missing") items.push(observation as any);
            }
        }
        return { latestLedger: latest, summary, items };
    }

    private async applyBatch(
        runId: string, items: Array<{key: IndexedKey; action: "restore_and_extend" | "extend"}>,
        action: "restore_and_extend" | "extend", summary: Record<string, number>,
    ): Promise<void> {
        try {
            if (action === "restore_and_extend") await this.submitFootprint(items.map(item => item.key), "restore");
            const hash = await this.submitFootprint(items.map(item => item.key), "extend");
            const latest = (await this.server.getLatestLedger()).sequence;
            const verified = await this.observe(items.map(item => item.key), latest);
            for (let i = 0; i < items.length; i++) {
                if (verified[i].status !== "safe") throw new Error(`Post-${action} verification returned ${verified[i].status}`);
                await this.repo.recordAction(runId, items[i].key.id, action, "verified", hash, undefined, verified[i].liveUntilLedger);
                if (action === "restore_and_extend") summary.restored++;
                summary.extended++;
                summary.verified++;
            }
        } catch (error: any) {
            if (items.length > 1) {
                for (const item of items) await this.applyBatch(runId, [item], action, summary);
                return;
            }
            if (error.message?.toLowerCase().includes("missing entry to restore")) {
                console.warn(`[Warning] Skipping key ${items[0].key.id} because it was deleted by the contract.`);
                await this.repo.recordAction(runId, items[0].key.id, action, "skipped", undefined, "Key permanently deleted from network");
                return;
            }
            summary.failures++;
            await this.repo.recordAction(runId, items[0].key.id, action, "failed", undefined, error.message);
        }
    }

    private async submitFootprint(keys: IndexedKey[], action: "restore" | "extend"): Promise<string> {
        const keypair = Keypair.fromSecret(this.config.sourceSecret!);
        const account = await this.server.getAccount(keypair.publicKey());
        const ledgerKeys = keys.map(key => parseKey(key.ledgerKeyXdr));
        const dataBuilder = new SorobanDataBuilder();
        const data = action === "restore"
            ? dataBuilder.setReadWrite(ledgerKeys).build()
            : dataBuilder.setReadOnly(ledgerKeys).build();
        const operation = action === "restore"
            ? Operation.restoreFootprint({})
            : Operation.extendFootprintTtl({ extendTo: extendToFor(keys[0].storageKind) });
        let transaction = new TransactionBuilder(account, { fee: "100000", networkPassphrase: this.config.networkPassphrase })
            .setSorobanData(data).addOperation(operation).setTimeout(60).build();
        transaction = await this.server.prepareTransaction(transaction);
        transaction.sign(keypair);
        const sent = await this.server.sendTransaction(transaction);
        if (sent.status !== "PENDING" && sent.status !== "DUPLICATE") throw new Error(`Transaction rejected: ${sent.status}`);
        for (let attempt = 0; attempt < 30; attempt++) {
            await new Promise(resolve => setTimeout(resolve, 2000));
            const response = await this.server.getTransaction(sent.hash);
            if (response.status === "SUCCESS") return sent.hash;
            if (response.status === "FAILED") throw new Error(`Transaction failed: ${sent.hash}`);
        }
        throw new Error(`Transaction timed out: ${sent.hash}`);
    }
}

function groupActions(items: Array<{key: IndexedKey; action: "restore_and_extend" | "extend"}>) {
    const groups = new Map<string, typeof items>();
    for (const item of items) {
        const id = `${item.action}:${extendToFor(item.key.storageKind)}`;
        groups.set(id, [...(groups.get(id) || []), item]);
    }
    return [...groups.entries()].map(([id, grouped]) => ({ action: id.startsWith("restore_and_extend") ? "restore_and_extend" as const : "extend" as const, items: grouped }));
}

function chunks<T>(items: T[], size: number): T[][] {
    const result: T[][] = [];
    for (let i = 0; i < items.length; i += size) result.push(items.slice(i, i + size));
    return result;
}
function counts(discovered: number): Record<string, number> {
    return { discovered, safe: 0, needs_extension: 0, archived: 0, missing: 0, error: 0 };
}
