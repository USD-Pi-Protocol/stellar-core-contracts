import {
    Keypair, Address, TransactionBuilder, Contract,
    nativeToScVal, Networks, scValToNative, xdr
} from "@stellar/stellar-sdk";
import { rpc } from "@stellar/stellar-sdk";
import { loadConfig } from "./src/config";

const ALICE_SECRET = "SCTV3GL5KVKO7AOYDW42X3YTA36DVVL3VRSTUDSLTSHPO2KUHFNFFZGT";
const NETWORK_PASSPHRASE = Networks.TESTNET;

const USST_TOKEN = "CBBEVVUUT3FXRN434AE23KLDLBPZFD75US5GHH6GFD6X6WAOEFOU5PCD";
const ISSUER_1 = "CDL5YIKNICWRW4K7W3GNMQPB7VWNUVF2DZWI4G6NBGEA5RAVNDPAQ55G";

async function main() {
    process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0";
    const config = loadConfig();
    const server = new rpc.Server(config.rpcUrl);
    const keypair = Keypair.fromSecret(ALICE_SECRET);
    const alice = keypair.publicKey();

    console.log(`=== Alice Allowance Approval Test ===`);
    console.log(`Alice (Owner): ${alice}`);
    console.log(`Spender (Issuer): ${ISSUER_1}`);

    try {
        const account = await server.getAccount(alice);
        const usstContract = new Contract(USST_TOKEN);

        // approve(from, spender, amount, live_until_ledger)
        const op = usstContract.call(
            "approve",
            new Address(alice).toScVal(),
            new Address(ISSUER_1).toScVal(),
            nativeToScVal(500000000000n, { type: "i128" }), // Approve 5,000 USST
            xdr.ScVal.scvU32(4000000)
        );

        let tx = new TransactionBuilder(account, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
            .addOperation(op).setTimeout(60).build();

        console.log("Simulating approval...");
        tx = await server.prepareTransaction(tx);
        tx.sign(keypair);

        console.log("Submitting approval...");
        const sent = await server.sendTransaction(tx);
        console.log(`Status: ${sent.status}, Hash: ${sent.hash}`);

        if (sent.status === "PENDING" || sent.status === "DUPLICATE") {
            const res = await waitForTx(server, sent.hash);
            console.log(`\n🎉 Approval confirmed in ledger ${res.ledger}!`);
            console.log(`Result XDR: ${res.resultXdr}`);
        }
    } catch (err: any) {
        console.error("Approval error:", err.message);
    }
}

async function waitForTx(server: rpc.Server, hash: string) {
    for (let attempt = 0; attempt < 30; attempt++) {
        await new Promise(resolve => setTimeout(resolve, 2000));
        const response = await server.getTransaction(hash);
        if (response.status === "SUCCESS") return response;
        if (response.status === "FAILED") {
            throw new Error(`Transaction FAILED on-chain: ${response.resultXdr}`);
        }
    }
    throw new Error("Transaction timed out waiting for confirmation.");
}

main().catch(console.error);
