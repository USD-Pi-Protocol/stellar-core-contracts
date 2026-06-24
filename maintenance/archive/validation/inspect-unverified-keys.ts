import { Repository } from "../../src/db/db";
import { loadConfig } from "../../src/config/config";

async function main() {
    const config = loadConfig();
    const repo = new Repository(config.databaseUrl);
    try {
        const res = await repo.pool.query(
            `SELECT id, contract_name, key_type, provenance, lifecycle_status, ledger_key_xdr
             FROM storage_keys
             WHERE network = $1
               AND lifecycle_status <> 'deleted'
               AND provenance <> 'ledger_meta'
               AND NOT (storage_kind = 'wasm' AND provenance = 'discovery')`,
            [config.network]
        );
        console.log(`=== Unverified Keys (${res.rows.length}) ===`);
        console.log(JSON.stringify(res.rows, null, 2));
    } finally {
        await repo.close();
    }
}
main().catch(console.error);
