/**
 * test-alice-tx.ts
 * Uses the "alice" key to check balance and attempt a USST transfer or mint
 */
import {
    Keypair, Address, TransactionBuilder, Contract,
    nativeToScVal, Networks, scValToNative, xdr
} from "@stellar/stellar-sdk";
import { rpc } from "@stellar/stellar-sdk";

const ALICE_SECRET = "SCTV3GL5KVKO7AOYDW42X3YTA36DVVL3VRSTUDSLTSHPO2KUHFNFFZGT";
const USST_TOKEN = "CBBEVVUUT3FXRN434AE23KLDLBPZFD75US5GHH6GFD6X6WAOEFOU5PCD";
const RPC_URL = "https://soroban-testnet.stellar.org";
const NETWORK_PASSPHRASE = Networks.TESTNET;

async function main() {
    process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0";
    const server = new rpc.Server(RPC_URL);
    const keypair = Keypair.fromSecret(ALICE_SECRET);
    const alice = keypair.publicKey();

    console.log(`=== Alice TX Test ===`);
    console.log(`Alice: ${alice}\n`);

    // Step 1: Check USST balance
    console.log("--- Step 1: Check USST balance ---");
    let balance = 0n;
    try {
        const account = await server.getAccount(alice);
        const contract = new Contract(USST_TOKEN);
        const op = contract.call("balance", new Address(alice).toScVal());
        const tx = new TransactionBuilder(account, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
            .addOperation(op).setTimeout(60).build();
        const sim = await server.simulateTransaction(tx);
        if (!rpc.Api.isSimulationError(sim)) {
            const retval = (sim as rpc.Api.SimulateTransactionSuccessResponse).result?.retval;
            if (retval) {
                balance = BigInt(scValToNative(retval));
                console.log(`USST balance: ${balance}`);
            }
        } else {
            console.log(`Balance check failed: ${(sim as any).error?.substring(0, 150)}`);
        }
    } catch (err: any) {
        console.log(`Balance error: ${err.message?.substring(0, 150)}`);
    }

    // Step 2: If balance > 0, do a transfer
    if (balance > 0n) {
        console.log("\n--- Step 2: Transferring 1 USST to random address ---");
        const recipient = Keypair.random().publicKey();
        console.log(`Recipient: ${recipient}`);
        try {
            const account = await server.getAccount(alice);
            const contract = new Contract(USST_TOKEN);
            const op = contract.call(
                "transfer",
                new Address(alice).toScVal(),
                new Address(recipient).toScVal(),
                nativeToScVal(1n, { type: "i128" })
            );
            let tx = new TransactionBuilder(account, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
                .addOperation(op).setTimeout(60).build();
            
            console.log("Simulating...");
            const sim = await server.simulateTransaction(tx);
            if (rpc.Api.isSimulationError(sim)) {
                console.log(`Simulation failed: ${(sim as any).error?.substring(0, 200)}`);
                return;
            }
            
            console.log("Simulation OK! Submitting...");
            tx = await server.prepareTransaction(tx);
            tx.sign(keypair);
            const sent = await server.sendTransaction(tx);
            console.log(`Status: ${sent.status}, Hash: ${sent.hash}`);

            if (sent.status === "PENDING" || sent.status === "DUPLICATE") {
                for (let i = 0; i < 30; i++) {
                    await new Promise(r => setTimeout(r, 2000));
                    const resp = await server.getTransaction(sent.hash);
                    if (resp.status === "SUCCESS") {
                        console.log(`\n🎉 Transfer confirmed in ledger ${resp.ledger}!`);
                        console.log(`Event emitted! Now run: npx ts-node run-debug-indexer.ts`);
                        console.log(`Then check: http://localhost:8080/v1/holders`);
                        return;
                    }
                    if (resp.status === "FAILED") {
                        console.log(`❌ Failed on-chain: ${resp.resultXdr}`);
                        return;
                    }
                }
            }
            return;
        } catch (err: any) {
            console.log(`Transfer error: ${err.message?.substring(0, 200)}`);
        }
    }

    // Step 3: Try mint (Alice might have MINTER role)
    console.log("\n--- Step 3: Trying mint (Alice might have MINTER role) ---");
    const mintRecipient = Keypair.random().publicKey();
    console.log(`Mint to: ${mintRecipient}`);
    try {
        const account = await server.getAccount(alice);
        const contract = new Contract(USST_TOKEN);
        const op = contract.call(
            "mint",
            new Address(alice).toScVal(),
            new Address(mintRecipient).toScVal(),
            nativeToScVal(100n, { type: "i128" })
        );
        let tx = new TransactionBuilder(account, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
            .addOperation(op).setTimeout(60).build();

        console.log("Simulating mint...");
        const sim = await server.simulateTransaction(tx);
        if (rpc.Api.isSimulationError(sim)) {
            console.log(`Mint simulation failed: ${(sim as any).error?.substring(0, 200)}`);
            console.log(`\n❌ Alice doesn't have mint permissions either.`);
            console.log(`You need the deployer key (GAQ44YTNFVMG2N3LFIUJA2AKQTXGSJBC3XNCMARQGHDFHD2TYZW6FIN3)`);
            return;
        }

        console.log("Simulation OK! Submitting mint...");
        tx = await server.prepareTransaction(tx);
        tx.sign(keypair);
        const sent = await server.sendTransaction(tx);
        console.log(`Status: ${sent.status}, Hash: ${sent.hash}`);

        if (sent.status === "PENDING" || sent.status === "DUPLICATE") {
            for (let i = 0; i < 30; i++) {
                await new Promise(r => setTimeout(r, 2000));
                const resp = await server.getTransaction(sent.hash);
                if (resp.status === "SUCCESS") {
                    console.log(`\n🎉 Mint confirmed in ledger ${resp.ledger}!`);
                    console.log(`Event emitted! Now run: npx ts-node run-debug-indexer.ts`);
                    console.log(`Then check: http://localhost:8080/v1/holders`);
                    return;
                }
                if (resp.status === "FAILED") {
                    console.log(`❌ Mint failed on-chain: ${resp.resultXdr}`);
                    return;
                }
            }
        }
    } catch (err: any) {
        console.log(`Mint error: ${err.message?.substring(0, 200)}`);
    }
}

main().catch(err => { console.error(err); process.exitCode = 1; });
