import { loadConfig } from "../../src/config/config";
import { Repository } from "../../src/db/db";

async function main() {
    process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0";
    const config = loadConfig();
    const repo = new Repository(config.databaseUrl);
    
    try {
        console.log("Checking database tables...");

        const contractsResult = await repo.pool.query("SELECT COUNT(*) FROM contracts");
        console.log(`- Contracts registered: ${contractsResult.rows[0].count}`);

        const indexedAccountsResult = await repo.pool.query("SELECT COUNT(*) FROM indexed_accounts");
        console.log(`- Indexed Accounts: ${indexedAccountsResult.rows[0].count}`);

        const processedEventsResult = await repo.pool.query("SELECT COUNT(*) FROM processed_events");
        console.log(`- Processed Events: ${processedEventsResult.rows[0].count}`);

        const storageKeysResult = await repo.pool.query("SELECT COUNT(*), key_type FROM storage_keys GROUP BY key_type");
        console.log("- Storage Keys breakdown:");
        for (const row of storageKeysResult.rows) {
            console.log(`  * ${row.key_type}: ${row.count}`);
        }

        const latestEvents = await repo.pool.query("SELECT event_type, contract_id, ledger FROM processed_events ORDER BY ledger DESC LIMIT 10");
        console.log("- Latest Ingested Events:");
        for (const row of latestEvents.rows) {
            console.log(`  * Ledger ${row.ledger} | Event: ${row.event_type} | Contract: ${row.contract_id}`);
        }

    } finally {
        await repo.close();
    }
}

main().catch(console.error);
