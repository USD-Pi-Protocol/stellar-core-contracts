import { Repository } from "../../src/db/db";
import { loadConfig } from "../../src/config/config";

async function main() {
    const config = loadConfig();
    const repo = new Repository(config.databaseUrl);
    try {
        const res = await repo.pool.query(
            "SELECT ledger, transaction_hash, event_type, payload FROM processed_events WHERE event_type IN ('put_event', 'mint_event') ORDER BY ledger DESC LIMIT 10"
        );
        console.log("=== Minted/Put Events in DB ===");
        for (const row of res.rows) {
            console.log(`Ledger: ${row.ledger} | Event: ${row.event_type} | Tx: ${row.transaction_hash}`);
            console.log(JSON.stringify(row.payload, null, 2));
            console.log("-----------------------------------------");
        }
    } finally {
        await repo.close();
    }
}
main().catch(console.error);
