import { Repository } from "./src/db";
import { loadConfig } from "./src/config";

async function main() {
    const config = loadConfig();
    const repo = new Repository(config.databaseUrl);
    try {
        console.log("Truncating all database tables...");
        await repo.pool.query(
            `TRUNCATE contracts, indexed_accounts, storage_keys, storage_key_changes, 
                      ledger_ingestion, ledger_gaps, event_checkpoints, processed_events, 
                      maintenance_runs, maintenance_items CASCADE`
        );
        console.log("Database cleared successfully!");
    } finally {
        await repo.close();
    }
}
main().catch(console.error);
