import {
    Keypair, Address, TransactionBuilder, Contract,
    nativeToScVal, xdr
} from "@stellar/stellar-sdk";
import { rpc } from "@stellar/stellar-sdk";
import { loadConfig } from "./src/config";

const ONDO_TOKEN = "CBAX3ONV37WHSEUM4TOM3CZOPHNYDZXYSOQNCMK2DJB4YG2WQFFBEFIV";
const ISSUER_1 = "CDL5YIKNICWRW4K7W3GNMQPB7VWNUVF2DZWI4G6NBGEA5RAVNDPAQ55G";

async function main() {
    const config = loadConfig();
    if (!config.sourceSecret) throw new Error("SOURCE_SECRET is required");
    const server = new rpc.Server(config.rpcUrl);
    const keypair = Keypair.fromSecret(config.sourceSecret);
    const alice = keypair.publicKey();

    console.log(`=== Alice Deposit & USST Mint Test ===`);
    console.log(`Alice: ${alice}`);

    // Step 1: Approve Issuer-1-Contract to spend Ondo RWA tokens on behalf of Alice
    console.log("\n--- Step 1: Approving Issuer-1-Contract to spend Ondo tokens ---");
    try {
        const account = await server.getAccount(alice);
        const tokenContract = new Contract(ONDO_TOKEN);
        
        // approve(owner, spender, amount, live_until_ledger)
        const op = tokenContract.call(
            "approve",
            new Address(alice).toScVal(),
            new Address(ISSUER_1).toScVal(),
            nativeToScVal(10000000000n, { type: "i128" }), // Approve 10,000,000,000 raw value
            xdr.ScVal.scvU32(4000000)
        );

        let tx = new TransactionBuilder(account, { fee: "100000", networkPassphrase: config.networkPassphrase })
            .addOperation(op).setTimeout(60).build();
        
        console.log("Simulating approval...");
        tx = await server.prepareTransaction(tx);
        tx.sign(keypair);

        console.log("Submitting approval...");
        const sent = await server.sendTransaction(tx);
        console.log(`Approval Status: ${sent.status}, Hash: ${sent.hash}`);

        if (sent.status === "PENDING" || sent.status === "DUPLICATE") {
            const res = await waitForTx(server, sent.hash);
            console.log(`✅ Approval confirmed in ledger ${res.ledger}`);
        } else {
            console.log("Approval failed");
            return;
        }
    } catch (err: any) {
        console.error("Approval error:", err.message);
        return;
    }

    // Step 2: Deposit Ondo tokens to Issuer-1-Contract to mint USST
    console.log("\n--- Step 2: Depositing 10,000 Ondo tokens ---");
    try {
        const account = await server.getAccount(alice);
        const issuerContract = new Contract(ISSUER_1);

        // deposit(caller, asset_value, min_usst_receive)
        // min_usst_receive is Option<u128>, which in ScVal is scvVoid
        const op = issuerContract.call(
            "deposit",
            new Address(alice).toScVal(),
            nativeToScVal(10000n, { type: "u128" }), // Deposit 10,000 raw amount
            xdr.ScVal.scvVoid()
        );

        let tx = new TransactionBuilder(account, { fee: "100000", networkPassphrase: config.networkPassphrase })
            .addOperation(op).setTimeout(60).build();

        console.log("Simulating deposit...");
        tx = await server.prepareTransaction(tx);
        tx.sign(keypair);

        console.log("Submitting deposit...");
        const sent = await server.sendTransaction(tx);
        console.log(`Deposit Status: ${sent.status}, Hash: ${sent.hash}`);

        if (sent.status === "PENDING" || sent.status === "DUPLICATE") {
            const res = await waitForTx(server, sent.hash);
            console.log(`\n🎉 Deposit succeeded! Confirmed in ledger ${res.ledger}`);
            console.log(`Result XDR: ${res.resultXdr}`);
        } else {
            console.log("Deposit failed");
        }
    } catch (err: any) {
        console.error("Deposit error:", err.message);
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
