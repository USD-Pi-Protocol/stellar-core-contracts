import { Keypair, Address, TransactionBuilder, Operation, nativeToScVal, Networks, scValToNative } from "@stellar/stellar-sdk";
import { loadConfig } from "./src/config";
import { rpc } from "@stellar/stellar-sdk";

async function main() {
    const config = loadConfig();
    if (!config.sourceSecret) throw new Error("SOURCE_SECRET is required");

    const server = new rpc.Server(config.rpcUrl);
    const keypair = Keypair.fromSecret(config.sourceSecret);
    const aliceAddress = keypair.publicKey();
    
    console.log(`Alice Address: ${aliceAddress}`);
    const usstTokenAddress = process.env.TEST_USST_CONTRACT_ID || "CBBEVVUUT3FXRN434AE23KLDLBPZFD75US5GHH6GFD6X6WAOEFOU5PCD";
    console.log(`USST Token: ${usstTokenAddress}`);

    const account = await server.getAccount(aliceAddress);
    
    const randomUser = process.env.TEST_TRANSFER_TO || Keypair.random().publicKey();
    console.log(`Target Recipient User: ${randomUser}`);

    // Arguments for transfer: from: Address, to: Address, amount: i128
    const args = [
        new Address(aliceAddress).toScVal(),
        new Address(randomUser).toScVal(),
        nativeToScVal(1, { type: "i128" }) // Transfer 1 unit of USST
    ];

    const operation = Operation.invokeContractFunction({
        contract: usstTokenAddress,
        function: "transfer",
        args: args
    });

    const networkPassphrase = config.network === "testnet" ? Networks.TESTNET : Networks.PUBLIC;

    let transaction = new TransactionBuilder(account, { fee: "100000", networkPassphrase })
        .addOperation(operation)
        .setTimeout(60)
        .build();

    console.log("Preparing transaction...");
    transaction = await server.prepareTransaction(transaction);
    transaction.sign(keypair);

    console.log("Submitting transaction to Stellar Testnet...");
    const sent = await server.sendTransaction(transaction);
    if (sent.status !== "PENDING" && sent.status !== "DUPLICATE") {
        throw new Error(`Transaction rejected: ${JSON.stringify(sent)}`);
    }

    console.log(`Transaction submitted! Hash: ${sent.hash}`);
    console.log("Waiting for ledger confirmation...");

    for (let attempt = 0; attempt < 30; attempt++) {
        await new Promise(resolve => setTimeout(resolve, 2000));
        const response = await server.getTransaction(sent.hash);
        if (response.status === "SUCCESS") {
            console.log(`\n[SUCCESS] Transaction successfully recorded in ledger ${response.ledger}!`);
            try {
                const eventsResponse = await server.getEvents({
                    startLedger: response.ledger,
                    endLedger: response.ledger,
                    filters: [
                        {
                            type: "contract",
                            contractIds: [usstTokenAddress]
                        }
                    ]
                });
                console.log(`Events emitted at ledger ${response.ledger}:`);
                for (const ev of eventsResponse.events) {
                    const topic = ev.topic.map(t => scValToNative(t));
                    const val = scValToNative(ev.value);
                    console.log(`- Topics: ${JSON.stringify(topic, bigintReplacer)} | Value: ${JSON.stringify(val, bigintReplacer)}`);
                }
            } catch (err: any) {
                console.error("Failed to query transaction events:", err.stack || err.message);
            }
            return;
        } else if (response.status === "FAILED") {
            throw new Error(`Transaction failed: ${response.resultXdr}`);
        }
    }
    console.log("Transaction timed out waiting for confirmation.");
}

function bigintReplacer(_key: string, value: unknown) {
    return typeof value === "bigint" ? value.toString() : value;
}

main().catch(console.error);
