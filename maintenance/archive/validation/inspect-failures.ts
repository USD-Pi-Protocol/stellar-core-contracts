import { Repository } from "../../src/db/db";
import { loadConfig } from "../../src/config/config";

async function main() {
    const config = loadConfig();
    const repo = new Repository(config.databaseUrl);
    try {
        const res = await repo.pool.query(
            `SELECT sk.contract_name, sk.key_type, mi.error, mi.action
             FROM maintenance_items mi
             JOIN storage_keys sk ON sk.id = mi.storage_key_id
             WHERE mi.run_id = 'cd97a2a1-c596-41f8-bd24-9ee1e4719e64'
               AND mi.action_status = 'failed'`
        );
        console.log("=== Failed Maintenance Items ===");
        console.log(JSON.stringify(res.rows, null, 2));
    } finally {
        await repo.close();
    }
}
main().catch(console.error);
