import { Repository } from "../../src/db/db";
import { loadConfig } from "../../src/config/config";

async function main() {
    const config = loadConfig();
    const repo = new Repository(config.databaseUrl);
    try {
        const res = await repo.pool.query(
            "SELECT contract_name, native_key, active, provenance, last_observed_ledger FROM storage_keys WHERE key_type='Allowance'"
        );
        console.log("=== Allowance Keys in DB ===");
        console.log(JSON.stringify(res.rows, null, 2));
    } finally {
        await repo.close();
    }
}
main().catch(console.error);
