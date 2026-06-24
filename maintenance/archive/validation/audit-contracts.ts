import { Repository } from "../../src/db/db";
import { loadConfig } from "../../src/config/config";
import fs from "fs";
import path from "path";

async function main() {
    const config = loadConfig();
    const repo = new Repository(config.databaseUrl);
    try {
        console.log("=== Auditing Contracts Table vs deployments.json ===");
        
        // Read deployments.json
        const deploymentsPath = path.join(process.cwd(), "deployments.json");
        const deployments = JSON.parse(fs.readFileSync(deploymentsPath, "utf8"));
        const newContractsMap = new Map<string, string>();
        const indexingDeployments = deployments.deployments.indexing.testnet;
        for (const [name, info] of Object.entries(indexingDeployments) as any) {
            newContractsMap.set(info.address, name);
        }

        // Query all contracts in database
        const dbContracts = await repo.pool.query("SELECT contract_id, name, source, active FROM contracts");
        console.log(`Found ${dbContracts.rows.length} contracts in database.`);
        
        let oldContractsCount = 0;
        let newContractsCount = 0;

        for (const row of dbContracts.rows) {
            const isNew = newContractsMap.has(row.contract_id);
            if (isNew) {
                newContractsCount++;
                console.log(`[NEW CONTRACT] Address: ${row.contract_id} | Config Name: ${newContractsMap.get(row.contract_id)} | DB Name: ${row.name} | Source: ${row.source} | Active: ${row.active}`);
            } else {
                oldContractsCount++;
                console.log(`[OLD/DISCOVERED CONTRACT] Address: ${row.contract_id} | DB Name: ${row.name} | Source: ${row.source} | Active: ${row.active}`);
            }
        }
        
        console.log("\n=== Summary ===");
        console.log(`New contracts matching deployments.json: ${newContractsCount}`);
        console.log(`Old/Unexpected contracts: ${oldContractsCount}`);
        
        if (oldContractsCount === 0) {
            console.log("✅ SUCCESS: The contracts table is completely clean of any old deployment data!");
        } else {
            console.log("⚠️ WARNING: There are old/unexpected contracts in the database.");
        }
    } finally {
        await repo.close();
    }
}
main().catch(console.error);
