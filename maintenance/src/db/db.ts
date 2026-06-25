import fs from "fs";
import path from "path";
import crypto from "crypto";
import { Pool, PoolClient } from "pg";
import { IndexedKey, KeyObservation, LifecycleStatus, Provenance, StorageKind } from "../utils/types";

export interface EventStream {
    streamNumber: number;
    contracts: Array<{contractId: string; name: string}>;
}

export interface EventBackfill {
    contractId: string;
    startLedger: number;
    targetLedger: number;
    ledger: number;
    cursor: string | null;
    status: "pending" | "running" | "completed" | "failed";
    error: string | null;
}

export function selectEventStream(
    streamCounts: ReadonlyMap<number, number>, checkpointedStreams: ReadonlySet<number>, capacity: number,
): number {
    const available = [...streamCounts.entries()]
        .find(([number, count]) => count < capacity && !checkpointedStreams.has(number))?.[0];
    return available ?? (streamCounts.size ? Math.max(...streamCounts.keys()) + 1 : 0);
}

export class Repository {
    readonly pool: Pool;

    constructor(databaseUrl: string) {
        this.pool = new Pool({ connectionString: databaseUrl });
    }

    async close(): Promise<void> { await this.pool.end(); }

    async migrate(): Promise<void> {
        await this.pool.query(fs.readFileSync(path.join(__dirname, "schema.sql"), "utf8"));
    }

    async transaction<T>(fn: (client: PoolClient) => Promise<T>): Promise<T> {
        const client = await this.pool.connect();
        try {
            await client.query("BEGIN");
            const result = await fn(client);
            await client.query("COMMIT");
            return result;
        } catch (error) {
            await client.query("ROLLBACK");
            throw error;
        } finally {
            client.release();
        }
    }

    async upsertContract(network: string, contractId: string, name: string, source: string, ledger?: number): Promise<void> {
        await this.pool.query(
            `INSERT INTO contracts(network, contract_id, name, source, last_observed_ledger)
             VALUES($1,$2,$3,$4,$5)
             ON CONFLICT(network, contract_id) DO UPDATE SET
               name=EXCLUDED.name, source=EXCLUDED.source,
               last_observed_ledger=COALESCE(EXCLUDED.last_observed_ledger, contracts.last_observed_ledger),
               updated_at=now()`,
            [network, contractId, name, source, ledger || null],
        );
    }

    async listContracts(network: string): Promise<Array<{contractId: string; name: string}>> {
        const result = await this.pool.query(`SELECT contract_id,name FROM contracts WHERE network=$1 AND active=true ORDER BY contract_id`, [network]);
        return result.rows.map(row => ({ contractId: row.contract_id, name: row.name }));
    }

    async ensureEventStreamAssignments(network: string, capacity = 25): Promise<EventStream[]> {
        return this.transaction(async client => {
            await client.query(`SELECT pg_advisory_xact_lock(hashtext($1))`, [`event-streams:${network}`]);
            const unassigned = await client.query(
                `SELECT c.contract_id
                 FROM contracts c
                 LEFT JOIN event_stream_assignments esa
                   ON esa.network=c.network AND esa.contract_id=c.contract_id
                 WHERE c.network=$1 AND c.active=true AND esa.contract_id IS NULL
                 ORDER BY c.contract_id`,
                [network],
            );
            const counts = await client.query(
                `SELECT esa.stream_number,count(*)::int AS count,
                        bool_or(ec.stream IS NOT NULL) AS checkpointed
                 FROM event_stream_assignments esa
                 LEFT JOIN event_checkpoints ec
                   ON ec.network=esa.network
                  AND ec.stream='protocol-events-' || esa.stream_number::text
                 WHERE esa.network=$1
                 GROUP BY esa.stream_number ORDER BY esa.stream_number`,
                [network],
            );
            const streamCounts = new Map<number, number>(
                counts.rows.map(row => [Number(row.stream_number), Number(row.count)]),
            );
            const checkpointedStreams = new Set<number>(
                counts.rows.filter(row => row.checkpointed).map(row => Number(row.stream_number)),
            );
            for (const row of unassigned.rows) {
                const streamNumber = selectEventStream(streamCounts, checkpointedStreams, capacity);
                if (!streamCounts.has(streamNumber)) {
                    streamCounts.set(streamNumber, 0);
                }
                await client.query(
                    `INSERT INTO event_stream_assignments(network,contract_id,stream_number)
                     VALUES($1,$2,$3) ON CONFLICT(network,contract_id) DO NOTHING`,
                    [network, row.contract_id, streamNumber],
                );
                streamCounts.set(streamNumber, (streamCounts.get(streamNumber) || 0) + 1);
            }
            const result = await client.query(
                `SELECT esa.stream_number,c.contract_id,c.name
                 FROM event_stream_assignments esa
                 JOIN contracts c ON c.network=esa.network AND c.contract_id=esa.contract_id
                 WHERE esa.network=$1 AND c.active=true
                 ORDER BY esa.stream_number,c.contract_id`,
                [network],
            );
            const streams = new Map<number, EventStream>();
            for (const row of result.rows) {
                const streamNumber = Number(row.stream_number);
                const stream = streams.get(streamNumber) || { streamNumber, contracts: [] };
                stream.contracts.push({ contractId: row.contract_id, name: row.name });
                streams.set(streamNumber, stream);
            }
            return [...streams.values()];
        });
    }

    async enqueueEventBackfill(
        network: string, contractId: string, startLedger: number, targetLedger: number,
        client: Pool | PoolClient = this.pool,
    ): Promise<void> {
        await client.query(
            `INSERT INTO event_contract_backfills(network,contract_id,start_ledger,target_ledger,ledger)
             VALUES($1,$2,$3,$4,$3)
             ON CONFLICT(network,contract_id) DO UPDATE SET
               start_ledger=LEAST(event_contract_backfills.start_ledger,EXCLUDED.start_ledger),
               target_ledger=GREATEST(event_contract_backfills.target_ledger,EXCLUDED.target_ledger),
               ledger=LEAST(event_contract_backfills.ledger,EXCLUDED.start_ledger),
               cursor=CASE
                   WHEN EXCLUDED.start_ledger < event_contract_backfills.start_ledger THEN NULL
                   ELSE event_contract_backfills.cursor
               END,
               status=CASE
                   WHEN event_contract_backfills.status='completed'
                    AND EXCLUDED.target_ledger <= event_contract_backfills.target_ledger THEN 'completed'
                   ELSE 'pending'
               END,
               error=NULL,completed_at=NULL,updated_at=now()`,
            [network, contractId, startLedger, targetLedger],
        );
    }

    async listPendingEventBackfills(network: string): Promise<EventBackfill[]> {
        const result = await this.pool.query(
            `SELECT contract_id,start_ledger,target_ledger,ledger,cursor,status,error
             FROM event_contract_backfills
             WHERE network=$1 AND status IN ('pending','running')
             ORDER BY created_at,contract_id`,
            [network],
        );
        return result.rows.map(row => ({
            contractId: row.contract_id,
            startLedger: Number(row.start_ledger),
            targetLedger: Number(row.target_ledger),
            ledger: Number(row.ledger),
            cursor: row.cursor,
            status: row.status,
            error: row.error,
        }));
    }

    async updateEventBackfill(
        network: string, contractId: string, ledger: number, cursor: string | null,
        status: "pending" | "running" | "completed" | "failed", error?: string,
    ): Promise<void> {
        await this.pool.query(
            `UPDATE event_contract_backfills
             SET ledger=$3,cursor=$4,status=$5,error=$6,updated_at=now(),
                 completed_at=CASE WHEN $5='completed' THEN now() ELSE NULL END
             WHERE network=$1 AND contract_id=$2`,
            [network, contractId, ledger, cursor, status, error || null],
        );
    }

    async upsertStorageKey(input: {
        network: string; contractId: string; contractName: string; storageKind: StorageKind;
        keyType: string; nativeKey?: Record<string, unknown>; ledgerKeyXdr: string;
        active?: boolean; historicallyImportant?: boolean; ledger?: number;
        lifecycleStatus?: LifecycleStatus; provenance?: Provenance; ledgerEntryXdr?: string;
        decodedValue?: unknown;
    }, client: Pool | PoolClient = this.pool): Promise<string> {
        const id = crypto.randomUUID();
        const result = await client.query(
            `INSERT INTO storage_keys(id,network,contract_id,contract_name,storage_kind,key_type,native_key,
               ledger_key_xdr,active,historically_important,first_observed_ledger,last_observed_ledger,
               lifecycle_status,provenance,ledger_entry_xdr,decoded_value,created_ledger)
             VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$11,$12,$13,$14,$15,$11)
             ON CONFLICT(network,contract_id,ledger_key_xdr) DO UPDATE SET
               contract_name=EXCLUDED.contract_name,key_type=EXCLUDED.key_type,
               native_key=CASE WHEN EXCLUDED.native_key = '{}'::jsonb THEN storage_keys.native_key ELSE EXCLUDED.native_key END,
               active=CASE WHEN EXCLUDED.provenance='ledger_meta' OR storage_keys.provenance<>'ledger_meta'
                    THEN EXCLUDED.active ELSE storage_keys.active END,
               historically_important=EXCLUDED.historically_important,
               last_observed_ledger=COALESCE(EXCLUDED.last_observed_ledger,storage_keys.last_observed_ledger),
               lifecycle_status=CASE WHEN EXCLUDED.provenance='ledger_meta' OR storage_keys.provenance<>'ledger_meta'
                    THEN EXCLUDED.lifecycle_status ELSE storage_keys.lifecycle_status END,
               provenance=CASE WHEN EXCLUDED.provenance='ledger_meta' THEN 'ledger_meta' ELSE storage_keys.provenance END,
               ledger_entry_xdr=COALESCE(EXCLUDED.ledger_entry_xdr,storage_keys.ledger_entry_xdr),
               decoded_value=COALESCE(EXCLUDED.decoded_value,storage_keys.decoded_value),
               created_ledger=COALESCE(storage_keys.created_ledger,EXCLUDED.created_ledger),
               archived_ledger=CASE WHEN EXCLUDED.provenance='ledger_meta' AND EXCLUDED.lifecycle_status='archived'
                    THEN EXCLUDED.last_observed_ledger ELSE storage_keys.archived_ledger END,
               deleted_ledger=CASE WHEN EXCLUDED.provenance='ledger_meta' AND EXCLUDED.lifecycle_status='deleted'
                    THEN EXCLUDED.last_observed_ledger ELSE storage_keys.deleted_ledger END,
               restored_ledger=CASE WHEN EXCLUDED.provenance='ledger_meta' AND EXCLUDED.lifecycle_status='live'
                    AND storage_keys.lifecycle_status='archived' THEN EXCLUDED.last_observed_ledger ELSE storage_keys.restored_ledger END,
               updated_at=now()
             RETURNING id`,
            [id,input.network,input.contractId,input.contractName,input.storageKind,input.keyType,
             JSON.stringify(input.nativeKey || {}),input.ledgerKeyXdr,input.active ?? true,
             input.historicallyImportant ?? true,input.ledger || null,input.lifecycleStatus || "live",
             input.provenance || "event",input.ledgerEntryXdr || null,
             input.decodedValue === undefined ? null : JSON.stringify(input.decodedValue, bigintReplacer)],
        );
        return result.rows[0].id;
    }

    async recordLedgerKeyChange(input: {
        network: string; ledger: number; contractId: string; contractName: string; storageKind: StorageKind;
        keyType: string; ledgerKeyXdr: string; lifecycleStatus: LifecycleStatus; ledgerEntryXdr?: string;
        decodedValue?: unknown;
    }, client: PoolClient): Promise<void> {
        await this.upsertStorageKey({
            ...input, active: input.lifecycleStatus !== "deleted", historicallyImportant: true,
            provenance: "ledger_meta",
        }, client);
        await client.query(
            `INSERT INTO storage_key_changes(network,ledger,ledger_key_xdr,contract_id,change_type,ledger_entry_xdr,decoded_value)
             VALUES($1,$2,$3,$4,$5,$6,$7)
             ON CONFLICT(network,ledger,ledger_key_xdr) DO UPDATE SET
               change_type=EXCLUDED.change_type,ledger_entry_xdr=EXCLUDED.ledger_entry_xdr,
               decoded_value=EXCLUDED.decoded_value`,
            [input.network,input.ledger,input.ledgerKeyXdr,input.contractId,input.lifecycleStatus,
             input.ledgerEntryXdr || null,input.decodedValue === undefined ? null : JSON.stringify(input.decodedValue, bigintReplacer)],
        );
    }

    async listAuditableKeys(network: string): Promise<IndexedKey[]> {
        const result = await this.pool.query(
            `SELECT DISTINCT ON (ledger_key_xdr) id, contract_id, contract_name, storage_kind, key_type, ledger_key_xdr, native_key,
                    active, historically_important, lifecycle_status, provenance
             FROM storage_keys WHERE network=$1 AND lifecycle_status <> 'deleted'
             ORDER BY ledger_key_xdr, contract_id, storage_kind, key_type`, [network],
        );
        return result.rows.map(row => ({
            id: row.id, contractId: row.contract_id, contractName: row.contract_name,
            storageKind: row.storage_kind, keyType: row.key_type, ledgerKeyXdr: row.ledger_key_xdr,
            nativeKey: row.native_key, active: row.active, historicallyImportant: row.historically_important,
            lifecycleStatus: row.lifecycle_status, provenance: row.provenance,
        }));
    }

    async coverage(network: string, latestLedger?: number, maxLag = 20): Promise<Record<string, unknown>> {
        const [ingestion, gaps, keys, eventStreams, eventBackfills] = await Promise.all([
            this.pool.query(`SELECT * FROM ledger_ingestion WHERE network=$1`, [network]),
            this.pool.query(`SELECT count(*)::int AS count FROM ledger_gaps WHERE network=$1 AND resolved=false`, [network]),
            this.pool.query(
                `SELECT count(*)::int AS total,
                    count(*) FILTER (WHERE lifecycle_status='live')::int AS live,
                    count(*) FILTER (WHERE lifecycle_status='archived')::int AS archived,
                    count(*) FILTER (WHERE lifecycle_status='deleted')::int AS deleted,
                    count(*) FILTER (
                        WHERE lifecycle_status<>'deleted' AND provenance<>'ledger_meta'
                          AND NOT (storage_kind='wasm' AND provenance='discovery')
                    )::int AS unverified
                 FROM storage_keys WHERE network=$1`, [network]),
            this.pool.query(
                `SELECT esa.stream_number,count(*)::int AS contract_count,
                        ec.ledger,ec.updated_at
                 FROM event_stream_assignments esa
                 LEFT JOIN event_checkpoints ec
                   ON ec.network=esa.network
                  AND ec.stream='protocol-events-' || esa.stream_number::text
                 JOIN contracts c ON c.network=esa.network AND c.contract_id=esa.contract_id
                 WHERE esa.network=$1 AND c.active=true
                 GROUP BY esa.stream_number,ec.ledger,ec.updated_at
                 ORDER BY esa.stream_number`,
                [network],
            ),
            this.pool.query(
                `SELECT count(*) FILTER (WHERE status IN ('pending','running'))::int AS pending,
                        count(*) FILTER (WHERE status='failed')::int AS failed,
                        count(*) FILTER (WHERE status='completed')::int AS completed
                 FROM event_contract_backfills WHERE network=$1`,
                [network],
            ),
        ]);
        const row = ingestion.rows[0] || {};
        const latest = latestLedger ?? Number(row.latest_network_ledger || 0);
        const last = Number(row.last_processed_ledger || 0);
        const lag = latest && last ? latest - last : null;
        const gapCount = Number(gaps.rows[0]?.count || 0);
        const unverified = Number(keys.rows[0]?.unverified || 0);
        const historicalReplayComplete = Boolean(row.historical_replay_complete);
        const streams = eventStreams.rows.map(stream => {
            const ledger = stream.ledger ? Number(stream.ledger) : null;
            return {
                streamNumber: Number(stream.stream_number),
                contractCount: Number(stream.contract_count),
                checkpointLedger: ledger,
                lag: latest && ledger ? latest - ledger : null,
                updatedAt: stream.updated_at || null,
            };
        });
        const backfills = {
            pending: Number(eventBackfills.rows[0]?.pending || 0),
            failed: Number(eventBackfills.rows[0]?.failed || 0),
            completed: Number(eventBackfills.rows[0]?.completed || 0),
        };
        const eventIndexingHealthy = streams.length > 0 && streams.every(stream =>
            stream.contractCount <= 25 && stream.lag !== null && stream.lag <= maxLag
        ) && backfills.pending === 0 && backfills.failed === 0;
        return {
            network, earliestRequiredLedger: row.earliest_required_ledger ? Number(row.earliest_required_ledger) : null,
            lastProcessedLedger: last || null, latestNetworkLedger: latest || null, ingestionLag: lag,
            historicalReplayComplete, ledgerGaps: gapCount, unresolvedErrors: Number(row.unresolved_errors || 0),
            unverifiedKeys: unverified, keys: keys.rows[0], eventStreams: streams,
            eventBackfills: backfills, eventIndexingHealthy,
            maintenanceAllowed: historicalReplayComplete && gapCount === 0 && unverified === 0 &&
                Number(row.unresolved_errors || 0) === 0 && lag !== null && lag <= maxLag &&
                eventIndexingHealthy,
        };
    }

    async assertMaintenanceAllowed(network: string, latestLedger: number, maxLag: number): Promise<void> {
        const coverage = await this.coverage(network, latestLedger, maxLag);
        if (!coverage.maintenanceAllowed) throw new Error(`Maintenance blocked by incomplete authoritative coverage: ${JSON.stringify(coverage)}`);
    }

    async markLedgerProcessed(network: string, ledger: number, latest: number, earliest?: number, complete = false, client: Pool | PoolClient = this.pool): Promise<void> {
        await client.query(
            `INSERT INTO ledger_ingestion(network,earliest_required_ledger,last_processed_ledger,latest_network_ledger,historical_replay_complete)
             VALUES($1,$2,$3,$4,$5)
             ON CONFLICT(network) DO UPDATE SET
               earliest_required_ledger=COALESCE(ledger_ingestion.earliest_required_ledger,EXCLUDED.earliest_required_ledger),
               last_processed_ledger=EXCLUDED.last_processed_ledger,latest_network_ledger=EXCLUDED.latest_network_ledger,
               historical_replay_complete=ledger_ingestion.historical_replay_complete OR EXCLUDED.historical_replay_complete,
               unresolved_errors=0,last_error=NULL,
               updated_at=now()`,
            [network,earliest || null,ledger,latest,complete],
        );
    }

    async recordIngestionFailure(network: string, error: string): Promise<void> {
        await this.pool.query(
            `INSERT INTO ledger_ingestion(network,unresolved_errors,last_error)
             VALUES($1,1,$2)
             ON CONFLICT(network) DO UPDATE SET
               unresolved_errors=ledger_ingestion.unresolved_errors+1,last_error=$2,updated_at=now()`,
            [network,error],
        );
    }

    async recordGap(network: string, from: number, to: number, reason: string): Promise<void> {
        await this.pool.query(
            `INSERT INTO ledger_gaps(network,from_ledger,to_ledger,reason) VALUES($1,$2,$3,$4)
             ON CONFLICT(network,from_ledger,to_ledger) DO UPDATE SET reason=$4,resolved=false`,
            [network,from,to,reason],
        );
    }

    async createRun(network: string, mode: string, parentRunId?: string): Promise<string> {
        const id = crypto.randomUUID();
        await this.pool.query(`INSERT INTO maintenance_runs(id,network,mode,parent_run_id,status) VALUES($1,$2,$3,$4,'running')`,
            [id, network, mode, parentRunId || null]);
        return id;
    }

    async recordObservation(runId: string, observation: KeyObservation): Promise<void> {
        await this.transaction(async client => {
            await client.query(
                `INSERT INTO maintenance_items(run_id,storage_key_id,audit_status,live_until_ledger,remaining_ledgers,error)
                 VALUES($1,$2,$3,$4,$5,$6)
                 ON CONFLICT(run_id,storage_key_id) DO UPDATE SET audit_status=EXCLUDED.audit_status,
                   live_until_ledger=EXCLUDED.live_until_ledger,remaining_ledgers=EXCLUDED.remaining_ledgers,error=EXCLUDED.error`,
                [runId, observation.keyId, observation.status, observation.liveUntilLedger, observation.remainingLedgers, observation.error || null],
            );
            if (observation.liveUntilLedger !== null && observation.liveUntilLedger !== undefined) {
                await client.query(
                    `UPDATE storage_keys SET last_live_until_ledger = $1 WHERE id = $2`,
                    [observation.liveUntilLedger, observation.keyId]
                );
            }
        });
    }

    async finishRun(runId: string, status: string, latestLedger: number, summary: Record<string, unknown>): Promise<void> {
        await this.pool.query(`UPDATE maintenance_runs SET status=$2,latest_ledger=$3,summary=$4,completed_at=now() WHERE id=$1`,
            [runId, status, latestLedger, JSON.stringify(summary)]);
    }

    async getApprovedAudit(runId: string, network: string): Promise<IndexedKey[]> {
        const audit = await this.pool.query(
            `SELECT id FROM maintenance_runs WHERE id=$1 AND network=$2 AND mode='audit' AND status='completed'`,
            [runId, network],
        );
        if (audit.rowCount === 0) throw new Error(`Audit run ${runId} is not a completed audit for ${network}`);
        const result = await this.pool.query(
            `SELECT sk.id,sk.contract_id,sk.contract_name,sk.storage_kind,sk.key_type,sk.ledger_key_xdr,
                    sk.native_key,sk.active,sk.historically_important,sk.lifecycle_status,sk.provenance
             FROM maintenance_runs mr JOIN maintenance_items mi ON mi.run_id=mr.id
             JOIN storage_keys sk ON sk.id=mi.storage_key_id
             WHERE mr.id=$1 AND mr.network=$2 AND mr.mode='audit' AND mr.status='completed'
               AND mi.audit_status IN ('needs_extension','archived') ORDER BY sk.storage_kind,sk.contract_id`,
            [runId, network],
        );
        return result.rows.map(row => ({
            id: row.id, contractId: row.contract_id, contractName: row.contract_name,
            storageKind: row.storage_kind, keyType: row.key_type, ledgerKeyXdr: row.ledger_key_xdr,
            nativeKey: row.native_key, active: row.active, historicallyImportant: row.historically_important,
            lifecycleStatus: row.lifecycle_status, provenance: row.provenance,
        }));
    }

    async recordAction(
        runId: string, keyId: string, action: string, status: string,
        txHash?: string, error?: string, verifiedLiveUntilLedger?: number | null
    ): Promise<void> {
        await this.transaction(async client => {
            await client.query(
                `INSERT INTO maintenance_items(run_id,storage_key_id,audit_status,action,action_status,transaction_hash,error,verified_live_until_ledger)
                 VALUES($1,$2,'pending',$3,$4,$5,$6,$7)
                 ON CONFLICT(run_id,storage_key_id) DO UPDATE SET action=$3,action_status=$4,transaction_hash=$5,error=$6,verified_live_until_ledger=$7`,
                [runId,keyId,action,status,txHash || null,error || null,verifiedLiveUntilLedger || null],
            );
            if (verifiedLiveUntilLedger !== null && verifiedLiveUntilLedger !== undefined) {
                await client.query(
                    `UPDATE storage_keys SET last_live_until_ledger = $1 WHERE id = $2`,
                    [verifiedLiveUntilLedger, keyId]
                );
            }
        });
    }

    async checkpoint(network: string, stream: string, ledger: number, cursor: string | null, client: PoolClient): Promise<void> {
        await client.query(
            `INSERT INTO event_checkpoints(network,stream,ledger,cursor) VALUES($1,$2,$3,$4)
             ON CONFLICT(network,stream) DO UPDATE SET ledger=$3,cursor=$4,updated_at=now()`,
            [network,stream,ledger,cursor],
        );
    }

    async getCheckpoint(network: string, stream: string): Promise<{ledger:number;cursor:string|null}|null> {
        const result = await this.pool.query(`SELECT ledger,cursor FROM event_checkpoints WHERE network=$1 AND stream=$2`, [network,stream]);
        return result.rows[0] ? { ledger: Number(result.rows[0].ledger), cursor: result.rows[0].cursor } : null;
    }

    async apiQuery(network: string, resource: string, limit: number, offset: number, contractId?: string): Promise<unknown[]> {
        const contractFilter = contractId ? " AND contract_id=$4" : "";
        const parameters: unknown[] = [network, limit, offset];
        if (contractId) parameters.push(contractId);
        if (resource === "holders") {
            const result = await this.pool.query(
                `SELECT sk.contract_id, sk.contract_name, sk.native_key->>'account' AS account, sk.active, sk.last_observed_ledger, sk.last_live_until_ledger,
                        EXISTS (
                            SELECT 1 FROM storage_keys bl
                            WHERE bl.network = sk.network
                              AND bl.contract_id = sk.contract_id
                              AND bl.key_type = 'Blacklisted'
                              AND bl.native_key->>'account' = sk.native_key->>'account'
                              AND bl.active = true
                        ) AS blacklisted
                 FROM storage_keys sk WHERE sk.network=$1 AND sk.key_type='Balance'${contractFilter}
                 ORDER BY sk.contract_name, account LIMIT $2 OFFSET $3`, parameters);
            return result.rows;
        }
        if (resource === "roles") {
            const result = await this.pool.query(
                `SELECT contract_id,contract_name,native_key->>'role' AS role,native_key->>'account' AS account,
                        active,last_observed_ledger,last_live_until_ledger
                 FROM storage_keys WHERE network=$1 AND key_type='RoleUser'${contractFilter}
                 ORDER BY contract_name,role,account LIMIT $2 OFFSET $3`, parameters);
            return result.rows;
        }
        if (resource === "blacklists") {
            const result = await this.pool.query(
                `SELECT contract_id,contract_name,native_key->>'account' AS account,active,last_observed_ledger,last_live_until_ledger
                 FROM storage_keys WHERE network=$1 AND key_type='Blacklisted'${contractFilter}
                 ORDER BY contract_name,account LIMIT $2 OFFSET $3`, parameters);
            return result.rows;
        }
        if (resource === "keys") {
            const result = await this.pool.query(
                `SELECT id,contract_id,contract_name,storage_kind,key_type,native_key,active,historically_important,
                        last_observed_ledger,last_live_until_ledger,archival_status,lifecycle_status,provenance
                 FROM storage_keys WHERE network=$1${contractFilter}
                 ORDER BY contract_name,key_type LIMIT $2 OFFSET $3`, parameters);
            return result.rows;
        }
        if (resource === "key-families") {
            const result = await this.pool.query(
                `SELECT key_type,count(*)::int AS count,
                        count(*) FILTER (WHERE lifecycle_status='live')::int AS live,
                        count(*) FILTER (WHERE lifecycle_status='archived')::int AS archived,
                        count(*) FILTER (WHERE lifecycle_status='deleted')::int AS deleted
                 FROM storage_keys WHERE network=$1 GROUP BY key_type ORDER BY key_type`, [network]);
            return result.rows;
        }
        if (resource === "runs") {
            const result = await this.pool.query(
                `SELECT id,mode,parent_run_id,status,latest_ledger,summary,created_at,completed_at
                 FROM maintenance_runs WHERE network=$1 ORDER BY created_at DESC LIMIT $2 OFFSET $3`,
                [network,limit,offset]);
            return result.rows;
        }
        if (resource === "status") {
            const result = await this.pool.query(
                `SELECT sk.contract_id, sk.contract_name, sk.storage_kind, sk.key_type, sk.native_key,
                        sk.last_live_until_ledger,
                        (sk.last_live_until_ledger - li.latest_network_ledger) AS remaining_ledgers,
                        sk.lifecycle_status
                 FROM storage_keys sk
                 JOIN ledger_ingestion li ON li.network = sk.network
                 WHERE sk.network=$1${contractFilter}
                   AND sk.last_live_until_ledger IS NOT NULL
                 ORDER BY remaining_ledgers ASC NULLS LAST
                 LIMIT $2 OFFSET $3`, parameters);
            return result.rows;
        }
        throw new Error(`Unsupported resource: ${resource}`);
    }

    async contractReaderQuery(network: string, contractId: string, functionName: string, params: string[]): Promise<any> {
        if (functionName === "balanceOf" && params.length >= 1) {
            const user = params[0];
            const result = await this.pool.query(
                `SELECT 
                   COALESCE(SUM(CASE WHEN payload->>'to' = $1 THEN (payload->>'amount')::NUMERIC ELSE 0 END), 0) -
                   COALESCE(SUM(CASE WHEN payload->>'from' = $1 THEN (payload->>'amount')::NUMERIC ELSE 0 END), 0) as balance
                 FROM processed_events 
                 WHERE contract_id = $2 AND event_type IN ('mint', 'burn', 'transfer')`,
                [user, contractId]
            );
            return { balance: result.rows[0].balance.toString() };
        }
        if (functionName === "totalSupply") {
            const result = await this.pool.query(
                `SELECT 
                   COALESCE(SUM(CASE WHEN event_type = 'mint' THEN (payload->>'amount')::NUMERIC ELSE 0 END), 0) -
                   COALESCE(SUM(CASE WHEN event_type = 'burn' THEN (payload->>'amount')::NUMERIC ELSE 0 END), 0) as total_supply
                 FROM processed_events 
                 WHERE contract_id = $1 AND event_type IN ('mint', 'burn')`,
                [contractId]
            );
            return { totalSupply: result.rows[0].total_supply.toString() };
        }
        if (functionName === "getNFTData" && params.length >= 1) {
            const tokenId = params[0];
            const result = await this.pool.query(
                `SELECT payload 
                 FROM processed_events 
                 WHERE contract_id = $1 AND payload->'value'->>'token_id' = $2 AND payload->'value' ? 'yld_metadata'
                 ORDER BY ledger DESC LIMIT 1`,
                [contractId, tokenId]
            );
            if (result.rows.length === 0) throw new Error("NFT data not found");
            const payloadValue = result.rows[0].payload.value;
            return {
                assetID: payloadValue.token_id?.toString() || tokenId,
                ...payloadValue.yld_metadata
            };
        }
        if (functionName === "getUserNFTs" && params.length >= 1) {
            const userAddress = params[0];
            const result = await this.pool.query(
                `SELECT payload 
                 FROM processed_events 
                 WHERE contract_id = $1 
                 AND event_type = 'DepositAsset' 
                 AND payload->'value'->>'yld_receiver' = $2
                 ORDER BY ledger ASC`,
                [contractId, userAddress]
            );
            return result.rows.map(row => {
                const payloadValue = row.payload.value;
                return {
                    assetID: payloadValue.token_id?.toString(),
                    ...payloadValue.yld_metadata
                };
            });
        }
        if (functionName === "getYieldClaimHistory" && params.length >= 1) {
            const userAddress = params[0];
            const result = await this.pool.query(
                `SELECT payload, ledger, processed_at
                 FROM processed_events 
                 WHERE contract_id = $1 
                 AND event_type = 'RewardClaimedEvent'
                 AND payload->'value'->>'token_id' IN (
                     SELECT payload->'value'->>'token_id' 
                     FROM processed_events 
                     WHERE event_type = 'DepositAsset' 
                     AND payload->'value'->>'yld_receiver' = $2
                 )
                 ORDER BY ledger DESC`,
                [contractId, userAddress]
            );
            return result.rows.map(row => {
                const payloadValue = row.payload.value;
                return {
                    userId: userAddress,
                    token_id: payloadValue.token_id?.toString(),
                    amount: payloadValue.amount?.toString(),
                    ledger: row.ledger,
                    timestamp: row.processed_at
                };
            });
        }
        throw new Error(`Function ${functionName} not supported or parameter mismatch`);
    }
}

function bigintReplacer(_key: string, value: unknown) { return typeof value === "bigint" ? value.toString() : value; }
