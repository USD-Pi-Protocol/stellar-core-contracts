import { rpc, scValToNative } from "@stellar/stellar-sdk";
import { loadConfig } from "./src/config";
import fs from "fs";
import path from "path";

async function main() {
    process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0";
    const config = loadConfig();
    const server = new rpc.Server(config.rpcUrl);

    // Read deployments
    const deploymentsPath = path.join(__dirname, "deployments.json");
    const deployments = JSON.parse(fs.readFileSync(deploymentsPath, "utf8"));
    const indexingContracts = deployments.deployments.indexing.testnet;

    const contractIds = Object.keys(indexingContracts).map((name: string) => indexingContracts[name].address);
    const chunk1 = contractIds.slice(0, 5);
    const chunk2 = contractIds.slice(5);
    const filters = [
        { type: "contract", contractIds: chunk1 },
        { type: "contract", contractIds: chunk2 }
    ];
    console.log(`Querying events for all 9 indexing contracts...`);
    
    try {
        const startLedger = 2992000;
        const latestLedger = (await server.getLatestLedger()).sequence;
        console.log(`Querying from ledger ${startLedger} to ${latestLedger}...`);
        
        let cursor: string | undefined = undefined;
        let allEvents: any[] = [];
        do {
            const request: any = cursor 
                ? { filters, cursor, limit: 1000 }
                : { filters, startLedger, limit: 1000 };
            
            const response = await server.getEvents(request);
            allEvents.push(...response.events);
            if (response.events.length < 1000) {
                break;
            }
            cursor = response.cursor;
        } while (true);

        console.log(`Found ${allEvents.length} events!`);
        for (const event of allEvents) {
            const topic = event.topic.map((t: any) => scValToNative(t));
            const value = scValToNative(event.value);
            const contractName = Object.keys(indexingContracts).find(name => indexingContracts[name].address === event.contractId) || event.contractId;
            console.log(`[${contractName}] Ledger: ${event.ledger} | Topics: ${JSON.stringify(topic, bigintReplacer)} | Value: ${JSON.stringify(value, bigintReplacer)}`);
        }
    } catch (e: any) {
        console.error("RPC query failed:", e.stack || e.message);
    }
}

function bigintReplacer(_key: string, value: unknown) {
    return typeof value === "bigint" ? value.toString() : value;
}

main().catch(console.error);
