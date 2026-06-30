import { Repository } from "../../src/db/db";
import { loadConfig } from "../../src/config/config";

async function main() {
    const config = loadConfig();
    const repo = new Repository(config.databaseUrl);
    try {
        const res = await repo.pool.query(
            "SELECT contract_name, native_key->>'account' AS account, decoded_value, provenance FROM storage_keys WHERE key_type='Balance'"
        );
        console.log("=== Decoded Balances in DB ===");
        console.log(JSON.stringify(res.rows, null, 2));
    } finally {
        await repo.close();
    }
}
main().catch(console.error);
