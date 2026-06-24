import { Keypair, Address, TransactionBuilder, Contract, nativeToScVal, Networks, rpc, xdr, scValToNative } from "@stellar/stellar-sdk";
const server = new rpc.Server("https://soroban-testnet.stellar.org");
import { loadConfig } from "./src/config";
import * as fs from "fs";

async function main() {
    process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0";
    const config = loadConfig();
    
    // Load worker
    const workersData = JSON.parse(fs.readFileSync("workers.json", "utf-8"));
    const worker = Keypair.fromSecret(workersData[0].secret);
    console.log("Worker:", worker.publicKey());
    
    const account = await server.getAccount(worker.publicKey());
    const issuerContract = new Contract("CBY56LQZ3RHIODXWILE5BGZOMPYKQH3LPWDJI4HVWZS4JR4ITWA4JU4Y");
    
    console.log("Depositing 10000n...");
    const depositOp = issuerContract.call("deposit", new Address(worker.publicKey()).toScVal(), nativeToScVal(10000n, {type: "u128"}), xdr.ScVal.scvVoid());
    
    let tx = new TransactionBuilder(account, { fee: "100000", networkPassphrase: Networks.TESTNET }).addOperation(depositOp).setTimeout(60).build();
    tx = await server.prepareTransaction(tx);
    tx.sign(worker);
    const sentDep = await server.sendTransaction(tx);
    
    for (let attempt = 0; attempt < 30; attempt++) {
        await new Promise(resolve => setTimeout(resolve, 2000));
        const response = await server.getTransaction(sentDep.hash);
        if (response.status === "SUCCESS") {
            console.log("SUCCESS!");
            return;
        } else if (response.status === "FAILED") {
            console.log("FAILED ON CHAIN");
            const resultXdrStr = (response as any).resultXdr.toXDR("base64");
            const txResult = xdr.TransactionResult.fromXDR(resultXdrStr, "base64");
            console.log(JSON.stringify(txResult, null, 2));
            return;
        }
    }
}
main();
