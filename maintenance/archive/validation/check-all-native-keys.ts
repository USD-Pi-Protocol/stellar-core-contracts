import { Repository } from "../../src/db/db";
import { loadConfig } from "../../src/config/config";

async function main() {
    const config = loadConfig();
    const repo = new Repository(config.databaseUrl);
    try {
        const res = await repo.pool.query(
            `SELECT key_type, count(*)::int AS total, count(*) FILTER (WHERE native_key = '{}'::jsonb)::int AS empty
             FROM storage_keys
             GROUP BY key_type
             ORDER BY key_type`
        );
        console.log("=== Empty native_key counts by key_type ===");
        console.log(JSON.stringify(res.rows, null, 2));
    } finally {
        await repo.close();
    }
}
main().catch(console.error);
