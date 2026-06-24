import { rpc } from "@stellar/stellar-sdk";
import { loadConfig } from "../src/config";

async function main() {
    const config = loadConfig();
    const server = new rpc.Server(config.rpcUrl);
    
    // Using Worker 1 address from the logs
    const workerAddr = "GCVXIY623HWOIZ2XZH5T7HDWZN5H2OJP3BYORW47EGXEUJS5CTZ2MV4J";
    console.log(`Querying events/history for worker: ${workerAddr}`);
    
    // Let's get the latest transactions from RPC
    // Wait, getTransactions is for ledgers. Let's use getEvents to find events for this contract/worker
    const events = await server.getEvents({
        startLedger: 3100000, // recent ledgers
        filters: [{
            topics: [
                // Any event matching the worker address as topic
                [workerAddr]
            ]
        }],
        limit: 10
    });
    
    console.log(`Found ${events.events.length} events:`);
    for (const ev of events.events) {
        console.log(`Event ID: ${ev.id}, TxHash: ${ev.txHash}, Type: ${ev.type}`);
    }
}
main().catch(console.error);
