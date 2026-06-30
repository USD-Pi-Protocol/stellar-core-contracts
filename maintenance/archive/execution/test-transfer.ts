import { Keypair, Address, TransactionBuilder, Contract, nativeToScVal } from "@stellar/stellar-sdk";
import { rpc } from "@stellar/stellar-sdk";
import { loadConfig } from "../../src/config/config";

const USST_TOKEN = "CCKGTDEHLT2VXXYS5N5MEV2CY4O7RV7SA32ST7IR4JITELTRIUZZ6MFU";
// A completely random, fresh testnet address that has never interacted with the contract
const randomAccount = Keypair.random();
const RANDOM_USER = randomAccount.publicKey();

async function main() {
    const config = loadConfig();
    if (!config.sourceSecret) throw new Error("SOURCE_SECRET is required");
    const server = new rpc.Server(config.rpcUrl);
    const keypair = Keypair.fromSecret(config.sourceSecret);
    const alice = keypair.publicKey();

    console.log(`=== Transferring USST to a completely new user ===`);
    console.log(`From (Alice): ${alice}`);
    console.log(`To (Random):  ${RANDOM_USER}`);

    try {
        const account = await server.getAccount(alice);
        const tokenContract = new Contract(USST_TOKEN);
        
        // transfer(from: Address, to: Address, amount: i128)
        const op = tokenContract.call(
            "transfer",
            Address.fromString(alice).toScVal(),
            Address.fromString(RANDOM_USER).toScVal(),
            nativeToScVal(50000000n, { type: "i128" }) // Transfer 5 USST
        );

        let tx = new TransactionBuilder(account, { fee: "100000", networkPassphrase: config.networkPassphrase })
            .addOperation(op).setTimeout(60).build();
        
        console.log("\nSimulating transfer...");
        tx = await server.prepareTransaction(tx);
        tx.sign(keypair);

        console.log("Submitting transfer...");
        const sent = await server.sendTransaction(tx);
        console.log(`Status: ${sent.status}, Hash: ${sent.hash}`);

        if (sent.status === "PENDING" || sent.status === "DUPLICATE") {
            for (let i = 0; i < 30; i++) {
                await new Promise(r => setTimeout(r, 2000));
                const res = await server.getTransaction(sent.hash);
                if (res.status === "SUCCESS") {
                    console.log(`✅ Transfer confirmed in ledger ${res.ledger}!`);
                    console.log(`\nNow go check http://localhost:8080/v1/holders! You should see the random user automatically appear!`);
                    return;
                }
            }
        }
    } catch (err: any) {
        console.error("Transfer error:", err.message);
    }
}

main().catch(console.error);
