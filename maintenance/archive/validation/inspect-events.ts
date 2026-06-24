import { Repository } from "../../src/db/db";
import { loadConfig } from "../../src/config/config";

async function main() {
    const config = loadConfig();
    const repo = new Repository(config.databaseUrl);
    try {
        const res = await repo.pool.query(
            "SELECT event_type, contract_id, ledger, payload FROM processed_events ORDER BY ledger ASC"
        );
        console.log("=== Processed Events in DB ===");
        for (const row of res.rows) {
            console.log(`Ledger ${row.ledger} | Contract: ${row.contract_id.slice(0, 10)} | Event: ${row.event_type}`);
            console.log(`  Payload: ${JSON.stringify(row.payload)}`);
        }
    } finally {
        await repo.close();
    }
}
main().catch(console.error);
