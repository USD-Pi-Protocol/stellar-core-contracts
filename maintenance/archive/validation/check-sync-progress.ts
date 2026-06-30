import { Repository } from "../../src/db/db";
import { loadConfig } from "../../src/config/config";

async function main() {
    const config = loadConfig();
    const repo = new Repository(config.databaseUrl);
    try {
        const res = await repo.pool.query("SELECT * FROM ledger_ingestion");
        console.log("=== Ledger Ingestion ===");
        console.log(JSON.stringify(res.rows, null, 2));
        const checkpoints = await repo.pool.query("SELECT * FROM event_checkpoints");
        console.log("=== Event Checkpoints ===");
        console.log(JSON.stringify(checkpoints.rows, null, 2));
    } finally {
        await repo.close();
    }
}
main().catch(console.error);
