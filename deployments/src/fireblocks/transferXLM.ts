// transferXLM.ts
import { TransactionOperation, TransferPeerPathType } from "@fireblocks/ts-sdk";
import { fireblocksAdmin } from "./fireblocksClient";
import * as dotenv from "dotenv";
dotenv.config();

const VAULT_ID = process.env.VAULT_ID!;
const ASSET_ID = "XLM_TEST";
const DESTINATION_ADDRESS =
    process.env.DESTINATION_ADDRESS || "GAQ44YTNFVMG2N3LFIUJA2AKQTXGSJBC3XNCMARQGHDFHD2TYZW6FIN3";
const AMOUNT = process.env.TRANSFER_AMOUNT || "2"; // XLM to send

async function sleep(ms: number) {
    return new Promise((r) => setTimeout(r, ms));
}

async function waitForCompletion(txId: string, maxWaitMs = 120_000) {
    const POLL_INTERVAL = 3000;
    const start = Date.now();

    console.log(`\n⏳ Polling transaction ${txId}...`);

    while (Date.now() - start < maxWaitMs) {
        const res = await fireblocksAdmin.transactions.getTransaction({ txId });
        const tx = res.data as any;
        const status = tx.status;

        console.log(`   Status: ${status}`);

        switch (status) {
            case "COMPLETED":
                console.log("\n✅ Transaction COMPLETED!");
                console.log(`   TX ID   : ${tx.id}`);
                console.log(`   Amount  : ${tx.amountInfo?.amount} ${ASSET_ID}`);
                console.log(`   Fee     : ${tx.feeInfo?.networkFee} XLM`);
                console.log(`   TX Hash : ${tx.txHash ?? "pending"}`);
                return tx;

            case "FAILED":
            case "REJECTED":
            case "CANCELLED":
            case "BLOCKED":
                console.error(`\n❌ Transaction ${status}`);
                console.error(`   Reason : ${tx.subStatus}`);
                console.error(JSON.stringify(tx, null, 2));
                return tx;

            default:
                // SUBMITTED, QUEUED, PENDING_SIGNATURE, BROADCASTING, CONFIRMING — keep polling
                await sleep(POLL_INTERVAL);
        }
    }

    console.error("❌ Timed out waiting for transaction.");
}

async function transferXLM() {
    console.log("===== XLM Transfer =====");
    console.log(`   From    : Vault ${VAULT_ID} (${ASSET_ID})`);
    console.log(`   To      : ${DESTINATION_ADDRESS}`);
    console.log(`   Amount  : ${AMOUNT} XLM`);
    console.log("========================\n");

    // ── Step 1: Create the transaction ────────────────────────────────────
    console.log("Step 1: Creating transaction...");
    const txRes = await fireblocksAdmin.transactions.createTransaction({
        transactionRequest: {
            assetId: ASSET_ID,
            operation: TransactionOperation.ContractCall,
            source: {
                type: TransferPeerPathType.VaultAccount,
                id: VAULT_ID,
            },
            destination: {
                type: TransferPeerPathType.OneTimeAddress,
                oneTimeAddress: {
                    address: DESTINATION_ADDRESS,
                },
            },
            amount: AMOUNT,
            note: "XLM testnet transfer from dev-testing vault",
        },
    });

    const tx = txRes.data as any;
    const txId = tx.id;
    console.log(`✅ Transaction created! ID: ${txId}`);
    console.log(`   Initial status: ${tx.status}`);

    // ── Step 2: Wait for completion ───────────────────────────────────────
    console.log("\nStep 2: Waiting for confirmation...");
    await waitForCompletion(txId);
}

transferXLM().catch(console.error);
