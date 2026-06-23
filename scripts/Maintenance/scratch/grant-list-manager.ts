import { Keypair, Address, TransactionBuilder, Contract, nativeToScVal, Networks, scValToNative } from "@stellar/stellar-sdk";
import { rpc } from "@stellar/stellar-sdk";
import { loadConfig } from "../src/config";

const ADMIN_SECRET = "SCTV3GL5KVKO7AOYDW42X3YTA36DVVL3VRSTUDSLTSHPO2KUHFNFFZGT";
const USST_TOKEN = "CCKGTDEHLT2VXXYS5N5MEV2CY4O7RV7SA32ST7IR4JITELTRIUZZ6MFU";
const NETWORK_PASSPHRASE = Networks.TESTNET;

async function waitForTx(server: rpc.Server, hash: string): Promise<any> {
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

async function main() {
    process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0";
    const config = loadConfig();
    const server = new rpc.Server(config.rpcUrl);

    const adminKeypair = Keypair.fromSecret(ADMIN_SECRET);
    const adminAddress = adminKeypair.publicKey();

    console.log(`Admin public key: ${adminAddress}`);
    console.log(`UsstToken contract: ${USST_TOKEN}`);

    const contract = new Contract(USST_TOKEN);
    const op = contract.call(
        "grant_role",
        new Address(adminAddress).toScVal(),
        new Address(adminAddress).toScVal(),
        nativeToScVal("LIST_MANAGER_ROLE", { type: "string" })
    );

    try {
        console.log("Fetching account sequence...");
        const account = await server.getAccount(adminAddress);
        let tx = new TransactionBuilder(account, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
            .addOperation(op)
            .setTimeout(60)
            .build();

        console.log("Simulating transaction...");
        const sim = await server.simulateTransaction(tx);
        if (rpc.Api.isSimulationError(sim)) {
            console.error("Simulation failed:", (sim as any).error);
            const events = (sim as any).events;
            if (events) {
                console.error("Simulation diagnostic events:", JSON.stringify(events, null, 2));
            }
            return;
        }

        console.log("Simulation succeeded! Preparing transaction...");
        tx = await server.prepareTransaction(tx);
        tx.sign(adminKeypair);

        console.log("Submitting transaction...");
        const sent = await server.sendTransaction(tx);
        console.log(`Transaction submitted. Hash: ${sent.hash}`);
        const result = await waitForTx(server, sent.hash);
        console.log("🎉 Successfully granted LIST_MANAGER_ROLE!");
        console.log(`Confirmed in ledger: ${result.ledger}`);
    } catch (err: any) {
        console.error("Error executing transaction:", err.message || err);
    }
}

main().catch(console.error);
