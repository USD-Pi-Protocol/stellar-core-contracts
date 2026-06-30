import { Repository } from "../../src/db/db";
import { loadConfig } from "../../src/config/config";
import { parseKey } from "../../src/utils/ledger-keys";
import { rpc } from "@stellar/stellar-sdk";

async function main() {
    const config = loadConfig();
    const repo = new Repository(config.databaseUrl);
    const server = new rpc.Server(config.rpcUrl);
    try {
        console.log("Verifying all unverified keys against Stellar Testnet...");
        const res = await repo.pool.query(
            `SELECT id, contract_name, key_type, ledger_key_xdr, provenance
             FROM storage_keys
             WHERE network = $1
               AND lifecycle_status <> 'deleted'
               AND provenance <> 'ledger_meta'`,
            [config.network]
        );
        console.log(`Found ${res.rows.length} unverified keys.`);
        let verifiedCount = 0;
        let deletedCount = 0;
        
        const keys = res.rows;
        for (let i = 0; i < keys.length; i += 100) {
            const batch = keys.slice(i, i + 100);
            try {
                const ledgerKeys = batch.map(row => parseKey(row.ledger_key_xdr));
                const response = await server.getLedgerEntries(...ledgerKeys);
                
                const foundKeys = new Set(response.entries.map(entry => entry.key.toXDR("base64")));
                
                for (const row of batch) {
                    if (foundKeys.has(row.ledger_key_xdr)) {
                        await repo.pool.query(
                            `UPDATE storage_keys SET provenance='ledger_meta', lifecycle_status='live', active=true WHERE id=$1`,
                            [row.id]
                        );
                        verifiedCount++;
                        console.log(`Verified live key: ${row.key_type} for ${row.contract_name}`);
                    } else {
                        // Not found on-chain: mark as deleted/inactive
                        await repo.pool.query(
                            `UPDATE storage_keys SET provenance='ledger_meta', lifecycle_status='deleted', active=false WHERE id=$1`,
                            [row.id]
                        );
                        deletedCount++;
                        console.log(`Marked as deleted (not found on-chain): ${row.key_type} for ${row.contract_name}`);
                    }
                }
            } catch (err: any) {
                console.error("Batch query failed:", err.message);
            }
        }
        
        console.log(`Successfully verified ${verifiedCount} live keys and marked ${deletedCount} keys as deleted.`);
    } finally {
        await repo.close();
    }
}
main().catch(console.error);
