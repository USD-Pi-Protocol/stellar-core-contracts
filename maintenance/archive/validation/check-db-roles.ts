import { Repository } from "../../src/db/db";
import { loadConfig } from "../../src/config/config";

async function main() {
    const config = loadConfig();
    const repo = new Repository(config.databaseUrl);
    try {
        const res = await repo.pool.query(
            "SELECT contract_name, native_key->>'role' AS role, native_key->>'account' AS account, active, provenance, last_observed_ledger, last_live_until_ledger FROM storage_keys WHERE key_type='RoleUser'"
        );
        console.log("=== RoleUser Keys in DB ===");
        console.log(JSON.stringify(res.rows, null, 2));

        const itemsRes = await repo.pool.query(
            `SELECT sk.contract_name, sk.native_key->>'role' AS role, mi.audit_status, mi.live_until_ledger, mi.remaining_ledgers, mi.action, mi.action_status, mi.verified_live_until_ledger
             FROM maintenance_items mi
             JOIN storage_keys sk ON mi.storage_key_id = sk.id
             WHERE sk.key_type='RoleUser'`
        );
        console.log("=== RoleUser Maintenance Items ===");
        console.log(JSON.stringify(itemsRes.rows, null, 2));
    } finally {
        await repo.close();
    }
}
main().catch(console.error);
