import { Repository } from "../../src/db/db";
import { loadConfig } from "../../src/config/config";

async function main() {
    const config = loadConfig();
    const repo = new Repository(config.databaseUrl);
    try {
        const res = await repo.pool.query(
            "SELECT event_type, count(*)::int AS count FROM processed_events GROUP BY event_type"
        );
        console.log("=== Event Types in DB ===");
        console.log(JSON.stringify(res.rows, null, 2));
    } finally {
        await repo.close();
    }
}
main().catch(console.error);
