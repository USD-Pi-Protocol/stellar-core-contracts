import { loadConfig } from "../../src/config/config";
import { Repository } from "../../src/db/db";

async function main() {
    const config = loadConfig();
    const repo = new Repository(config.databaseUrl);
    
    console.log("=== All Balance keys in DB ===");
    const result = await repo.pool.query(
        `SELECT contract_id, contract_name, native_key->>'account' AS account, active, last_observed_ledger 
         FROM storage_keys WHERE network=$1 AND key_type='Balance' 
         ORDER BY last_observed_ledger DESC`,
        [config.network]
    );
    for (const row of result.rows) {
        console.log(`  Account: ${row.account} | Ledger: ${row.last_observed_ledger} | Active: ${row.active}`);
    }
    console.log(`\nTotal Balance keys: ${result.rows.length}`);
    
    await repo.close();
}
main().catch(console.error);
