import { loadConfig } from "../../src/config/config";
import { Repository } from "../../src/db/db";

async function main() {
    const config = loadConfig();
    const repo = new Repository(config.databaseUrl);

    console.log("=== YldToken Data in DB ===\n");

    // 1. Check contracts table
    console.log("--- contracts table ---");
    const contracts = await repo.pool.query(
        `SELECT contract_id, name, source, last_observed_ledger FROM contracts WHERE network=$1 AND (name ILIKE '%yld%' OR name ILIKE '%yield%')`,
        [config.network]
    );
    for (const row of contracts.rows) {
        console.log(`  ${row.name} | ${row.contract_id} | source: ${row.source} | ledger: ${row.last_observed_ledger}`);
    }
    console.log(`  Total: ${contracts.rows.length}`);

    // 2. Check storage_keys table
    console.log("\n--- storage_keys table ---");
    const keys = await repo.pool.query(
        `SELECT sk.contract_id, sk.contract_name, sk.key_type, sk.storage_kind, sk.active, sk.last_observed_ledger
         FROM storage_keys sk WHERE sk.network=$1 AND (sk.contract_name ILIKE '%yld%' OR sk.contract_name ILIKE '%yield%')
         ORDER BY sk.contract_name, sk.key_type`,
        [config.network]
    );
    for (const row of keys.rows) {
        console.log(`  ${row.contract_name} | ${row.key_type} | ${row.storage_kind} | active: ${row.active} | ledger: ${row.last_observed_ledger}`);
    }
    console.log(`  Total: ${keys.rows.length}`);

    // 3. Check processed_events table
    console.log("\n--- processed_events table ---");
    const yldContracts = contracts.rows.map((r: any) => r.contract_id);
    if (yldContracts.length > 0) {
        const events = await repo.pool.query(
            `SELECT event_type, contract_id, ledger, transaction_hash FROM processed_events 
             WHERE network=$1 AND contract_id = ANY($2) ORDER BY ledger DESC LIMIT 10`,
            [config.network, yldContracts]
        );
        for (const row of events.rows) {
            console.log(`  ${row.event_type} | ${row.contract_id.slice(0,12)}... | ledger: ${row.ledger}`);
        }
        console.log(`  Total: ${events.rows.length}`);
    } else {
        console.log("  No YLD contract IDs found to query events.");
    }

    // 4. Summary of ALL tables
    console.log("\n=== All DB Tables Summary ===");
    const tables = await repo.pool.query(
        `SELECT table_name FROM information_schema.tables WHERE table_schema='public' ORDER BY table_name`
    );
    for (const row of tables.rows) {
        const count = await repo.pool.query(`SELECT count(*)::int AS c FROM ${row.table_name}`);
        console.log(`  ${row.table_name}: ${count.rows[0].c} rows`);
    }

    await repo.close();
}
main().catch(console.error);
