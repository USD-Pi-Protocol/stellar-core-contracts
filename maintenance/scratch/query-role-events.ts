import { Repository } from "./src/db";
import { loadConfig } from "./src/config";

async function main() {
    process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0";
    const config = loadConfig();
    const repo = new Repository(config.databaseUrl);
    try {
        const res = await repo.pool.query(
            "SELECT event_id, ledger, event_type, contract_id, payload FROM processed_events WHERE event_type ILIKE '%role%'"
        );
        console.log(JSON.stringify(res.rows, null, 2));
    } finally {
        await repo.close();
    }
}
main().catch(console.error);
