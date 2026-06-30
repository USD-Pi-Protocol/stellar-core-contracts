import {
    Keypair, Address, TransactionBuilder, Contract,
    nativeToScVal, Networks, scValToNative, xdr
} from "@stellar/stellar-sdk";
import { rpc } from "@stellar/stellar-sdk";
import { loadConfig } from "./src/config";
import https from "https";
import http from "http";

const ALICE_SECRET = "SCTV3GL5KVKO7AOYDW42X3YTA36DVVL3VRSTUDSLTSHPO2KUHFNFFZGT";
const NETWORK_PASSPHRASE = Networks.TESTNET;

const CONTRACTS = {
    UsstToken: "CCKGTDEHLT2VXXYS5N5MEV2CY4O7RV7SA32ST7IR4JITELTRIUZZ6MFU",
    Issuer: "CBY56LQZ3RHIODXWILE5BGZOMPYKQH3LPWDJI4HVWZS4JR4ITWA4JU4Y",
    RwaToken: "CBLF2GHBIBQZS4AJGPH2A34LBINP23EUHHW4CBYUJWPE7LD4GUG7ELCB"
};

async function waitForTx(server: rpc.Server, hash: string): Promise<any> {
    for (let attempt = 0; attempt < 30; attempt++) {
        await new Promise(resolve => setTimeout(resolve, 1000));
        const response = await server.getTransaction(hash);
        if (response.status === "SUCCESS") return response;
        if (response.status === "FAILED") {
            throw new Error(`Transaction FAILED on-chain: ${response.resultXdr}`);
        }
    }
    throw new Error("Transaction timed out waiting for confirmation.");
}

function fundAccount(address: string): Promise<void> {
    return new Promise((resolve, reject) => {
        https.get(`https://friendbot.stellar.org/?addr=${address}`, (res) => {
            if (res.statusCode && res.statusCode >= 200 && res.statusCode < 300) {
                resolve();
            } else {
                reject(new Error(`Friendbot returned status code ${res.statusCode}`));
            }
        }).on("error", (err) => {
            reject(err);
        });
    });
}

function queryHolders(): Promise<any> {
    return new Promise((resolve, reject) => {
        http.get("http://localhost:8080/v1/holders", (res) => {
            let data = "";
            res.on("data", (chunk) => data += chunk);
            res.on("end", () => {
                try {
                    resolve(JSON.parse(data));
                } catch {
                    reject(new Error("Failed to parse API response"));
                }
            });
        }).on("error", (err) => reject(err));
    });
}

async function main() {
    process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0";
    const config = loadConfig();
    const server = new rpc.Server(config.rpcUrl);
    
    // Alice (Admin)
    const aliceKeypair = Keypair.fromSecret(ALICE_SECRET);
    const alice = aliceKeypair.publicKey();

    // Generate test keys
    const senderKeypair = Keypair.random();
    const sender = senderKeypair.publicKey();
    const receiverKeypair = Keypair.random();
    const receiver = receiverKeypair.publicKey();

    console.log(`[Setup] Sender: ${sender}`);
    console.log(`[Setup] Receiver: ${receiver}`);

    console.log("[Setup] Funding accounts...");
    await fundAccount(sender);
    await fundAccount(receiver);

    console.log("[Setup] Minting Franklin RWA tokens to Sender...");
    const rwaAmount = 2000000000n; // 2,000 RWA tokens
    const aliceAccount = await server.getAccount(alice);
    const rwaContract = new Contract(CONTRACTS.RwaToken);
    const mintOp = rwaContract.call("mint", new Address(alice).toScVal(), new Address(sender).toScVal(), nativeToScVal(rwaAmount, { type: "u128" }));
    let mintTx = new TransactionBuilder(aliceAccount, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE }).addOperation(mintOp).setTimeout(60).build();
    mintTx = await server.prepareTransaction(mintTx);
    mintTx.sign(aliceKeypair);
    const sentMint = await server.sendTransaction(mintTx);
    await waitForTx(server, sentMint.hash);

    console.log("[Setup] Approving Issuer to spend Sender's RWA tokens...");
    const senderAccount = await server.getAccount(sender);
    const approveOp = rwaContract.call("approve", new Address(sender).toScVal(), new Address(CONTRACTS.Issuer).toScVal(), nativeToScVal(rwaAmount, { type: "i128" }), xdr.ScVal.scvU32(4000000));
    let approveTx = new TransactionBuilder(senderAccount, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE }).addOperation(approveOp).setTimeout(60).build();
    approveTx = await server.prepareTransaction(approveTx);
    approveTx.sign(senderKeypair);
    const sentApprove = await server.sendTransaction(approveTx);
    await waitForTx(server, sentApprove.hash);

    console.log("[Setup] Depositing Sender's RWA tokens to Issuer to get USST...");
    const senderAccount2 = await server.getAccount(sender);
    const issuerContract = new Contract(CONTRACTS.Issuer);
    const depositOp = issuerContract.call("deposit", new Address(sender).toScVal(), nativeToScVal(rwaAmount, { type: "u128" }), xdr.ScVal.scvVoid());
    let depositTx = new TransactionBuilder(senderAccount2, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE }).addOperation(depositOp).setTimeout(60).build();
    depositTx = await server.prepareTransaction(depositTx);
    depositTx.sign(senderKeypair);
    const sentDeposit = await server.sendTransaction(depositTx);
    await waitForTx(server, sentDeposit.hash);
    console.log("[Setup] Setup completed! Sender is funded with USST.");

    // Now perform the measured transfer
    console.log("\n==================================================");
    console.log("🚀 STARTING MEASURED USST TRANSFER");
    console.log("==================================================");
    const transferStartTime = Date.now();
    
    const senderAccount3 = await server.getAccount(sender);
    const usstContract = new Contract(CONTRACTS.UsstToken);
    const transferOp = usstContract.call("transfer", new Address(sender).toScVal(), new Address(receiver).toScVal(), nativeToScVal(100000000000000000000n, { type: "i128" })); // 100 USST
    let transferTx = new TransactionBuilder(senderAccount3, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE }).addOperation(transferOp).setTimeout(60).build();
    transferTx = await server.prepareTransaction(transferTx);
    transferTx.sign(senderKeypair);
    
    console.log(`[Time 0.00s] Submitting USST transfer transaction to Stellar...`);
    const sentTransfer = await server.sendTransaction(transferTx);
    
    console.log(`[Time ${((Date.now() - transferStartTime) / 1000).toFixed(2)}s] Transaction submitted! Hash: ${sentTransfer.hash}. Polling for ledger confirmation...`);
    const txResponse = await waitForTx(server, sentTransfer.hash);
    const txConfirmedTime = Date.now();
    console.log(`[Time ${((txConfirmedTime - transferStartTime) / 1000).toFixed(2)}s] Transaction CONFIRMED on-chain in ledger ${txResponse.ledger}!`);

    console.log("Polling /v1/holders API for receiver...");
    let apiPollStart = Date.now();
    let reflected = false;
    for (let poll = 0; poll < 60; poll++) {
        try {
            const holders = await queryHolders();
            const receiverRow = holders.rows.find((row: any) => row.account === receiver && row.contract_name === "UsstToken");
            if (receiverRow) {
                const apiReflectedTime = Date.now();
                console.log(`\n🎉 INSTANT REFLECTION DETECTED!`);
                console.log(`- Time since transaction submission: ${((apiReflectedTime - transferStartTime) / 1000).toFixed(2)}s`);
                console.log(`- Time since on-chain ledger confirmation: ${((apiReflectedTime - txConfirmedTime) / 1000).toFixed(2)}s`);
                console.log(`- Expiry / Observation Ledger: ${receiverRow.last_observed_ledger}`);
                reflected = true;
                break;
            }
        } catch (_) {}
        process.stdout.write(".");
        await new Promise(resolve => setTimeout(resolve, 500));
    }
    
    if (!reflected) {
        console.log("\n❌ Timeout: Key did not reflect in holders list within 30 seconds.");
    }
}

main().catch(console.error);
