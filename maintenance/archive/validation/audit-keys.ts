import { Repository } from "../../src/db/db";
import { loadConfig } from "../../src/config/config";
import fs from "fs";
import path from "path";

async function main() {
    const config = loadConfig();
    const repo = new Repository(config.databaseUrl);
    try {
        console.log("=== Auditing Storage Keys and Changes for Old Data ===");
        
        // Read deployments.json
        const deploymentsPath = path.join(process.cwd(), "deployments.json");
        const deployments = JSON.parse(fs.readFileSync(deploymentsPath, "utf8"));
        const newContractsSet = new Set<string>();
        const indexingDeployments = deployments.deployments.indexing.testnet;
        for (const [name, info] of Object.entries(indexingDeployments) as any) {
            newContractsSet.add(info.address);
        }

        // Query all unique contract_ids present in storage_keys table
        const skContracts = await repo.pool.query("SELECT DISTINCT contract_id, contract_name FROM storage_keys");
        let skOldCount = 0;
        for (const row of skContracts.rows) {
            if (!newContractsSet.has(row.contract_id)) {
                skOldCount++;
                console.log(`[WARNING] Old Contract ID found in storage_keys table: ${row.contract_id} (${row.contract_name})`);
            }
        }

        // Query all unique contract_ids present in storage_key_changes table
        const skcContracts = await repo.pool.query("SELECT DISTINCT contract_id FROM storage_key_changes");
        let skcOldCount = 0;
        for (const row of skcContracts.rows) {
            if (!newContractsSet.has(row.contract_id)) {
                skcOldCount++;
                console.log(`[WARNING] Old Contract ID found in storage_key_changes table: ${row.contract_id}`);
            }
        }

        // Query all unique contract_ids present in processed_events table
        const peContracts = await repo.pool.query("SELECT DISTINCT contract_id FROM processed_events");
        let peOldCount = 0;
        for (const row of peContracts.rows) {
            if (!newContractsSet.has(row.contract_id)) {
                peOldCount++;
                console.log(`[WARNING] Old Contract ID found in processed_events table: ${row.contract_id}`);
            }
        }

        console.log("\n=== Audit Summary ===");
        console.log(`Old contracts in storage_keys: ${skOldCount}`);
        console.log(`Old contracts in storage_key_changes: ${skcOldCount}`);
        console.log(`Old contracts in processed_events: ${peOldCount}`);

        if (skOldCount === 0 && skcOldCount === 0 && peOldCount === 0) {
            console.log("✅ SUCCESS: Database has absolutely zero trace of any old contract data!");
        } else {
            console.log("⚠️ WARNING: Found database rows matching old contracts!");
        }
    } finally {
        await repo.close();
    }
}
main().catch(console.error);
