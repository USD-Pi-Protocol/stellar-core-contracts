import {
    Keypair, Address, TransactionBuilder, Contract,
    nativeToScVal, Networks, scValToNative, xdr
} from "@stellar/stellar-sdk";
import { rpc } from "@stellar/stellar-sdk";
import { loadConfig } from "./src/config";

const ALICE_SECRET = "SCTV3GL5KVKO7AOYDW42X3YTA36DVVL3VRSTUDSLTSHPO2KUHFNFFZGT";
const NETWORK_PASSPHRASE = Networks.TESTNET;

const DISTRIBUTOR_1 = "CBK46N57MW4WMWZF7CBXC3PQRRPPFJHI3XT6O6ACMDBF6Q5SD7H3KSDG";
const TOKEN_ID = 195n; // Alice's NFT token ID we minted in the deposit test

async function main() {
    process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0";
    const config = loadConfig();
    const server = new rpc.Server(config.rpcUrl);
    const keypair = Keypair.fromSecret(ALICE_SECRET);
    const alice = keypair.publicKey();

    console.log(`=== Alice Claim Yield Test ===`);
    console.log(`Alice: ${alice}`);
    console.log(`NFT Token ID: ${TOKEN_ID}`);

    try {
        const account = await server.getAccount(alice);
        const distContract = new Contract(DISTRIBUTOR_1);

        // claim(caller, id)
        const op = distContract.call(
            "claim",
            new Address(alice).toScVal(),
            nativeToScVal(TOKEN_ID, { type: "u64" })
        );

        let tx = new TransactionBuilder(account, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
            .addOperation(op).setTimeout(60).build();

        console.log("Simulating claim...");
        const sim = await server.simulateTransaction(tx);
        if (rpc.Api.isSimulationError(sim)) {
            console.log(`Simulation error: ${sim.error}`);
            console.log("This might be because no rewards have accrued yet or the token has not expired.");
            return;
        }

        console.log("Simulation OK! Preparing transaction...");
        tx = await server.prepareTransaction(tx);
        tx.sign(keypair);

        console.log("Submitting transaction...");
        const sent = await server.sendTransaction(tx);
        console.log(`Status: ${sent.status}, Hash: ${sent.hash}`);

        if (sent.status === "PENDING" || sent.status === "DUPLICATE") {
            const res = await waitForTx(server, sent.hash);
            console.log(`\n🎉 Claim transaction confirmed in ledger ${res.ledger}!`);
            console.log(`Result XDR: ${res.resultXdr}`);
        }
    } catch (err: any) {
        console.error("Claim error:", err.message);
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
