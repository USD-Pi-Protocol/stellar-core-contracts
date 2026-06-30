import { Keypair, Address, TransactionBuilder, Contract, nativeToScVal, Networks, scValToNative } from "@stellar/stellar-sdk";
import { rpc } from "@stellar/stellar-sdk";
import { loadConfig } from "./src/config";
import fs from "fs";
import path from "path";

const ALICE_PUBLIC = "GBB3O2TXWCWKJ5PPORXY3BCIL6XIEMDVYJBQWWIWLY4BTHRQKOZDQ3WJ";
const NETWORK_PASSPHRASE = Networks.TESTNET;

async function checkAdmin(server: rpc.Server, contractAddress: string, accountAddress: string) {
    try {
        const contract = new Contract(contractAddress);
        const op = contract.call(
            "has_role",
            new Address(accountAddress).toScVal(),
            nativeToScVal("DEFAULT_ADMIN_ROLE", { type: "string" })
        );
        const accountObj = await server.getAccount(accountAddress);
        const tx = new TransactionBuilder(accountObj, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
            .addOperation(op).setTimeout(60).build();
        const sim = await server.simulateTransaction(tx);
        if (!rpc.Api.isSimulationError(sim)) {
            const retval = (sim as rpc.Api.SimulateTransactionSuccessResponse).result?.retval;
            if (retval) {
                return scValToNative(retval);
            }
        }
    } catch (err: any) {}
    return false;
}

async function main() {
    process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0";
    const config = loadConfig();
    const server = new rpc.Server(config.rpcUrl);

    const deploymentsPath = path.join(process.cwd(), "deployments.json");
    console.log(`Reading deployments from ${deploymentsPath}`);
    const data = JSON.parse(fs.readFileSync(deploymentsPath, "utf8"));

    const addresses = new Set<string>();
    
    function extractAddresses(obj: any) {
        if (!obj || typeof obj !== "object") return;
        if (typeof obj.address === "string") {
            addresses.add(obj.address);
        }
        for (const val of Object.values(obj)) {
            extractAddresses(val);
        }
    }
    extractAddresses(data);

    console.log(`Found ${addresses.size} unique contract addresses in deployments.json.`);
    console.log(`Checking DEFAULT_ADMIN_ROLE for ${ALICE_PUBLIC} on all of them...\n`);

    for (const addr of addresses) {
        const isAdmin = await checkAdmin(server, addr, ALICE_PUBLIC);
        if (isAdmin) {
            console.log(`[FOUND] Admin on: ${addr}`);
        } else {
            console.log(`- ${addr}: false`);
        }
    }
}

main().catch(console.error);
