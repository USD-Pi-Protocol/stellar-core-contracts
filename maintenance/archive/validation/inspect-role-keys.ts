import { Repository } from "../../src/db/db";
import { loadConfig } from "../../src/config/config";
import { parseKey } from "../../src/utils/ledger-keys";
import { scValToNative } from "@stellar/stellar-sdk";

async function main() {
    const config = loadConfig();
    const repo = new Repository(config.databaseUrl);
    try {
        const res = await repo.pool.query(
            "SELECT contract_name, ledger_key_xdr, native_key, provenance FROM storage_keys WHERE key_type='RoleUser'"
        );
        console.log("=== RoleUser storage_keys in DB ===");
        for (const row of res.rows) {
            const keyObj = parseKey(row.ledger_key_xdr);
            const contractData = keyObj.contractData();
            const scValKey = contractData.key();
            const nativeKeyVal = scValToNative(scValKey);
            console.log(`Contract: ${row.contract_name}`);
            console.log(`Ledger Key XDR: ${row.ledger_key_xdr}`);
            const vecVal = scValKey.vec();
            if (vecVal) {
                console.log(`Element 0 (Symbol):`, vecVal[0].switch().name);
                console.log(`Element 1 (Role):`, vecVal[1].switch().name, `Val:`, scValToNative(vecVal[1]));
                console.log(`Element 2 (Account):`, vecVal[2].switch().name, `Val:`, scValToNative(vecVal[2]));
            }
            console.log(`Parsed Native Val:`, JSON.stringify(nativeKeyVal, (k, v) => typeof v === 'bigint' ? v.toString() : v));
            console.log(`Stored native_key:`, JSON.stringify(row.native_key));
            console.log("---------------------------------------");
        }
    } finally {
        await repo.close();
    }
}
main().catch(console.error);
