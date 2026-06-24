import { Repository } from "./db";
import { loadConfig } from "../config/config";
import { parseKey } from "../utils/ledger-keys";
import { scValToNative, xdr } from "@stellar/stellar-sdk";

async function main() {
    const config = loadConfig();
    const repo = new Repository(config.databaseUrl);
    try {
        console.log("Restoring all empty native_keys in database from ledger_key_xdr...");
        const res = await repo.pool.query(
            "SELECT id, contract_name, key_type, ledger_key_xdr FROM storage_keys WHERE native_key = '{}'::jsonb"
        );
        console.log(`Found ${res.rows.length} keys with empty native_key.`);
        let count = 0;
        for (const row of res.rows) {
            try {
                const keyObj = parseKey(row.ledger_key_xdr);
                if (keyObj.switch() !== xdr.LedgerEntryType.contractData()) {
                    continue;
                }
                const contractData = keyObj.contractData();
                const scValKey = contractData.key();
                const nativeVal = scValToNative(scValKey);
                if (!Array.isArray(nativeVal)) {
                    continue;
                }
                const keyType = row.key_type;
                let nativeKeyObj: Record<string, any> | null = null;
                if (keyType === "RoleUser") {
                    nativeKeyObj = { role: String(nativeVal[1]), account: String(nativeVal[2]) };
                } else if (keyType === "Blacklisted") {
                    nativeKeyObj = { account: String(nativeVal[1]) };
                } else if (keyType === "NftMetaData" || keyType === "Owner" || keyType === "StakingData") {
                    nativeKeyObj = { tokenId: Number(nativeVal[1]) };
                } else if (keyType === "Asset" || keyType === "AssetDeposits") {
                    nativeKeyObj = { assetId: Number(nativeVal[1]) };
                } else if (keyType === "Balance") {
                    nativeKeyObj = { account: String(nativeVal[1]) };
                } else if (keyType === "Allowance") {
                    nativeKeyObj = { owner: String(nativeVal[1]), spender: String(nativeVal[2]) };
                }

                if (nativeKeyObj) {
                    await repo.pool.query(
                        `UPDATE storage_keys SET native_key=$1 WHERE id=$2`,
                        [JSON.stringify(nativeKeyObj), row.id]
                    );
                    count++;
                }
            } catch (err: any) {
                console.error(`Failed to restore key ID ${row.id} of type ${row.key_type}:`, err.message);
            }
        }
        console.log(`Successfully restored ${count} native_key values!`);
    } finally {
        await repo.close();
    }
}
main().catch(console.error);
