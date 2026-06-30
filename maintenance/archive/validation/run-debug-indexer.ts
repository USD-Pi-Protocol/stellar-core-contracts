import { Address, nativeToScVal, rpc, scValToNative, xdr } from "@stellar/stellar-sdk";
import { loadConfig } from "../../src/config/config";
import { Repository } from "../../src/db/db";
import { discoverConfiguredContracts } from "../../src/utils/discovery";
import { keyXdr, vecKey } from "../../src/utils/ledger-keys";
import { log, logError } from "../../src/utils/log";

const STREAM = "protocol-events";

async function main() {
    process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0";
    const config = loadConfig();
    const repo = new Repository(config.databaseUrl);
    const server = new rpc.Server(config.rpcUrl);

    try {
        await repo.migrate();
        const contractsCount = await discoverConfiguredContracts(config, repo, server);
        console.log(`Discovered ${contractsCount} contracts.`);

        const fromLedgerStr = process.argv.indexOf("--from-ledger") >= 0 
            ? process.argv[process.argv.indexOf("--from-ledger") + 1] 
            : null;
        let fromLedger = fromLedgerStr ? Number(fromLedgerStr) : 2862000;

        // Fetch latest ledger sequence dynamically and subtract 110,000 to find a safe start ledger
        const latestLedger = (await server.getLatestLedger()).sequence;
        const oldestLedger = latestLedger - 110000;
        console.log(`Latest network ledger: ${latestLedger}. Derived oldest available ledger estimate: ${oldestLedger}`);

        if (fromLedger < oldestLedger) {
            console.log(`Adjusting start ledger from ${fromLedger} to derived oldest available: ${oldestLedger}`);
            fromLedger = oldestLedger;
        }

        console.log(`Starting backfill from ledger: ${fromLedger}`);
        await indexEventsFixed(config, repo, server, fromLedger);
        console.log("Backfill completed successfully!");

    } finally {
        await repo.close();
    }
}

async function indexEventsFixed(config: any, repo: Repository, server: rpc.Server, fromLedger: number) {
    let checkpoint = await repo.getCheckpoint(config.network, STREAM);
    let nextLedger = fromLedger ?? checkpoint?.ledger ?? config.ledgerStart ?? 1;
    let cursor = fromLedger ? undefined : checkpoint?.cursor || undefined;

    do {
        const contracts = await repo.listContracts(config.network);
        if (!contracts.length) throw new Error("No protocol contracts are indexed. Run `indexer discover` first.");
        const filters = chunks(contracts.map(item => item.contractId), 5)
            .map(contractIds => ({ type: "contract" as const, contractIds }));
        
        const request: any = cursor
            ? { filters, cursor, limit: 10000 }
            : { filters, startLedger: nextLedger, limit: 10000 };

        const response = await server.getEvents(request);
        
        if (response.events.length > 0) {
            console.log(`Found ${response.events.length} events in current chunk. Ingesting...`);
            for (const event of response.events) {
                await ingestEvent(config, repo, event);
                nextLedger = event.ledger;
            }
            cursor = response.cursor;
        } else {
            cursor = response.cursor || cursor;
        }

        const currentScannedLedger = cursor ? parseLedgerFromCursor(cursor) : nextLedger;
        
        // Progress checkpoint even with 0 events
        await repo.transaction(async client => {
            await repo.checkpoint(config.network, STREAM, currentScannedLedger, cursor || null, client);
        });

        console.log(`Scanned up to ledger: ${currentScannedLedger} / Network Latest: ${response.latestLedger}`);

        if (currentScannedLedger >= response.latestLedger) {
            break;
        }
        if (response.events.length < 10000 && currentScannedLedger >= response.latestLedger) {
            break;
        }
    } while (true);
}

function parseLedgerFromCursor(cursor: string): number {
    const parts = cursor.split("-");
    const num = BigInt(parts[0]);
    return Number(num >> 32n);
}

async function ingestEvent(config: any, repo: Repository, event: rpc.Api.EventResponse): Promise<void> {
    const contractId = String(event.contractId || "");
    if (!contractId) return;
    const topic = event.topic.map(value => scValToNative(value));
    const rawValue = scValToNative(event.value) as any;
    const eventType = String(topic[0] || "unknown");
    const value = normalizeEvent(eventType, topic, rawValue);
    const contractResult = await repo.pool.query(`SELECT name FROM contracts WHERE network=$1 AND contract_id=$2`, [config.network, contractId]);
    const contractName = contractResult.rows[0]?.name || contractId;

    await repo.transaction(async client => {
        const inserted = await client.query(
            `INSERT INTO processed_events(network,event_id,ledger,transaction_hash,operation_index,event_type,contract_id,payload)
             VALUES($1,$2,$3,$4,$5,$6,$7,$8) ON CONFLICT(network,event_id) DO NOTHING RETURNING event_id`,
            [config.network,event.id,event.ledger,event.txHash,event.operationIndex,eventType,contractId,
             JSON.stringify({ topic, value }, bigintReplacer)],
        );
        if (inserted.rowCount === 0) return;

        await client.query(
            `INSERT INTO contracts(network,contract_id,name,source,last_observed_ledger)
             VALUES($1,$2,$3,'events',$4) ON CONFLICT(network,contract_id) DO UPDATE SET last_observed_ledger=$4,updated_at=now()`,
            [config.network,contractId,contractName,event.ledger],
        );
        for (const discovered of discoveredContracts(value)) {
            await client.query(
                `INSERT INTO contracts(network,contract_id,name,source,last_observed_ledger)
                 VALUES($1,$2,$3,'registry-event',$4)
                 ON CONFLICT(network,contract_id) DO UPDATE SET name=$3,last_observed_ledger=$4,updated_at=now()`,
                [config.network,discovered.contractId,discovered.name,event.ledger],
            );
            await repo.upsertStorageKey({
                network: config.network, contractId: discovered.contractId, contractName: discovered.name,
                storageKind: "instance", keyType: "ContractInstance", ledgerKeyXdr: keyXdr(
                    xdr.LedgerKey.contractData(new xdr.LedgerKeyContractData({
                        contract: new Address(discovered.contractId).toScAddress(),
                        key: xdr.ScVal.scvLedgerKeyContractInstance(),
                        durability: xdr.ContractDataDurability.persistent(),
                    })),
                ), ledger: event.ledger,
            }, client);
        }
        for (const address of addressesIn({ topic, value })) {
            await client.query(
                `INSERT INTO indexed_accounts(network,account_id,first_observed_ledger,last_observed_ledger)
                 VALUES($1,$2,$3,$3) ON CONFLICT(network,account_id) DO UPDATE SET last_observed_ledger=$3`,
                [config.network,address,event.ledger],
            );
        }
        for (const key of deriveKeys(contractId, contractName, eventType, value)) {
            await repo.upsertStorageKey({ network: config.network, contractId, contractName, ledger: event.ledger, ...key }, client);
        }
        await repo.checkpoint(config.network, STREAM, event.ledger, event.id, client);
    });
}

function discoveredContracts(value: any): Array<{contractId: string; name: string}> {
    const asset = value?.asset || value;
    const fields: Record<string, string> = {
        token: "AssetToken", issuer: "AssetIssuer", oracle: "AssetOracle", reward_distributor: "YieldDistributor",
        core: "CoreContract",
    };
    const result: Array<{contractId: string; name: string}> = [];
    for (const [field, name] of Object.entries(fields)) {
        if (!asset?.[field]) continue;
        try {
            const contractId = String(asset[field]);
            new Address(contractId);
            result.push({ contractId, name: `${name}-${contractId.slice(0, 8)}` });
        } catch (_) {}
    }
    return result;
}

function deriveKeys(contractId: string, contractName: string, eventType: string, value: any) {
    const keys: any[] = [];
    const add = (keyType: string, key: xdr.LedgerKey, nativeKey: Record<string, unknown>, active = true) =>
        keys.push({ storageKind: "persistent" as const, keyType, nativeKey, active, historicallyImportant: true, ledgerKeyXdr: keyXdr(key) });
    const address = (field: string) => value?.[field] && new Address(String(value[field])).toScVal();
    const tokenId = Number(value?.token_id ?? value?.id);

    if (eventType === "RoleGranted" || eventType === "RoleRevoked") {
        add("RoleUser", vecKey(contractId, "RoleUser", [
            nativeToScVal(String(value.role), { type: "string" }), new Address(String(value.account)).toScVal(),
        ]), { role: value.role, account: value.account }, eventType === "RoleGranted");
    }
    if (eventType === "Blacklisted" || eventType === "UnBlacklisted") {
        add("Blacklisted", vecKey(contractId, "Blacklisted", [new Address(String(value.account)).toScVal()]),
            { account: value.account }, eventType === "Blacklisted");
    }
    if (eventType === "MintEvent" || eventType === "BurnEvent" || eventType === "transfer") {
        if (Number.isFinite(tokenId)) {
            add("NftMetaData", vecKey(contractId, "NftMetaData", [xdr.ScVal.scvU32(tokenId)]), { tokenId });
            add("Owner", vecKey(contractId, "Owner", [xdr.ScVal.scvU32(tokenId)]), { tokenId }, eventType !== "BurnEvent");
        }
    }
    if (eventType === "StakingEnabledEvent" || eventType === "StakingDisabledEvent" || eventType === "RewardClaimedEvent") {
        add("StakingData", vecKey(contractId, "StakingData", [xdr.ScVal.scvU64(xdr.Uint64.fromString(String(tokenId)))]),
            { tokenId });
    }
    if (REGISTER_ASSET_EVENTS.has(eventType) && Number.isFinite(tokenId)) {
        add("Asset", vecKey(contractId, "Asset", [xdr.ScVal.scvU64(xdr.Uint64.fromString(String(tokenId)))]), { assetId: tokenId });
    }
    if (REGISTER_DEPOSIT_EVENTS.has(eventType) && Number.isFinite(tokenId)) {
        add("AssetDeposits", vecKey(contractId, "AssetDeposits", [xdr.ScVal.scvU64(xdr.Uint64.fromString(String(tokenId)))]), { assetId: tokenId });
    }
    if (["transfer","mint","burn","BridgeMint","BridgeBurn"].includes(eventType)) {
        for (const field of ["from","to"]) {
            if (address(field)) add("Balance", vecKey(contractId, "Balance", [address(field)]), { account: value[field] });
        }
    }
    if (["approve","Approval"].includes(eventType) && address("from") && address("spender")) {
        add("Allowance", vecKey(contractId, "Allowance", [address("from"), address("spender")]),
            { owner: value.from, spender: value.spender }, Number(value.amount ?? 1) !== 0);
    }
    return keys;
}

const REGISTER_ASSET_EVENTS = new Set([
    "AddAssetEvent", "SetupAssetEvent", "CutUpdateEvent", "LimitUpdateEvent", "FeeUpdateEvent",
    "DurationUpdateEvent", "AdditionalBufferUpdateEvent", "OracleUpdateEvent", "AssetStateUpdateEvent",
]);
const REGISTER_DEPOSIT_EVENTS = new Set(["AssetDepositIncrementEvent", "AssetDepositDecrementEvent"]);

function normalizeEvent(eventType: string, topic: any[], rawValue: any): any {
    const value = rawValue && typeof rawValue === "object" && !Array.isArray(rawValue)
        ? { ...rawValue } : { amount: rawValue };
    if (eventType === "transfer" || eventType === "mint" || eventType === "burn") {
        if (topic[1] !== undefined) value.from = topic[1];
        if (topic[2] !== undefined) value.to = topic[2];
    }
    if (eventType === "approve" || eventType === "Approval") {
        if (topic[1] !== undefined) value.from = topic[1];
        if (topic[2] !== undefined) value.spender = topic[2];
    }
    return value;
}

function addressesIn(value: unknown): string[] {
    const result = new Set<string>();
    const visit = (v: unknown) => {
        if (typeof v === "string") { try { new Address(v); result.add(v); } catch (_) {} }
        else if (Array.isArray(v)) v.forEach(visit);
        else if (v && typeof v === "object") Object.values(v as any).forEach(visit);
    };
    visit(value);
    return [...result];
}

function bigintReplacer(_key: string, value: unknown) { return typeof value === "bigint" ? value.toString() : value; }
function chunks<T>(items: T[], size: number): T[][] {
    const result: T[][] = [];
    for (let i = 0; i < items.length; i += size) result.push(items.slice(i, i + size));
    return result;
}

main().catch(error => { logError("debug_indexer_failed", error); process.exitCode = 1; });
