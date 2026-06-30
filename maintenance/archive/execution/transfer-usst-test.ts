import {
    Keypair, Address, TransactionBuilder, Contract,
    nativeToScVal, Networks, scValToNative, xdr
} from "@stellar/stellar-sdk";
import { rpc } from "@stellar/stellar-sdk";
import { loadConfig } from "../../src/config/config";
import https from "https";
import http from "http";

const ALICE_SECRET = "SCTV3GL5KVKO7AOYDW42X3YTA36DVVL3VRSTUDSLTSHPO2KUHFNFFZGT";
const NETWORK_PASSPHRASE = Networks.TESTNET;

const CONTRACTS = {
    UsstToken: "CCKGTDEHLT2VXXYS5N5MEV2CY4O7RV7SA32ST7IR4JITELTRIUZZ6MFU",
    YldToken: "CDCUSDOREN2RZAVAHYXRCGV4KTXKAOTFZMCMZ33USZHVEFE2UK24GWLA",
    Issuer: "CBY56LQZ3RHIODXWILE5BGZOMPYKQH3LPWDJI4HVWZS4JR4ITWA4JU4Y",
    RwaToken: "CBLF2GHBIBQZS4AJGPH2A34LBINP23EUHHW4CBYUJWPE7LD4GUG7ELCB"
};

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
        http.get("http://localhost:8082/v1/holders", (res) => {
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
    
    // Alice (Admin / Minter)
    const aliceKeypair = Keypair.fromSecret(ALICE_SECRET);
    const alice = aliceKeypair.publicKey();

    // Generate Charlie2 (Sender) and Dave (Receiver)
    const charlieKeypair = Keypair.random();
    const charlie = charlieKeypair.publicKey();
    const daveKeypair = Keypair.random();
    const dave = daveKeypair.publicKey();

    console.log(`Charlie2 (Sender): ${charlie}`);
    console.log(`Dave (Receiver): ${dave}`);

    // Step 1: Fund both
    console.log("\n--- Step 1: Funding Charlie2 and Dave via Friendbot ---");
    await fundAccount(charlie);
    await fundAccount(dave);
    console.log("Accounts funded successfully!");

    // Step 2: Mint RWA tokens (Franklin) to Charlie2 using Alice's key
    console.log("\n--- Step 2: Minting Franklin RWA tokens to Charlie2 ---");
    const rwaAmount = 5000000000n; // 5,000 tokens
    try {
        const aliceAccount = await server.getAccount(alice);
        const rwaContract = new Contract(CONTRACTS.RwaToken);
        const mintOp = rwaContract.call(
            "mint",
            new Address(alice).toScVal(),
            new Address(charlie).toScVal(),
            nativeToScVal(rwaAmount, { type: "u128" })
        );
        let mintTx = new TransactionBuilder(aliceAccount, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
            .addOperation(mintOp).setTimeout(60).build();
        mintTx = await server.prepareTransaction(mintTx);
        mintTx.sign(aliceKeypair);
        const sentMint = await server.sendTransaction(mintTx);
        await waitForTx(server, sentMint.hash);
        console.log(`🎉 Mint succeeded!`);
    } catch (err: any) {
        console.error("Minting failed:", err);
        return;
    }

    // Step 3: Approve Issuer to spend Charlie2's Franklin tokens
    console.log("\n--- Step 3: Approving Issuer to spend Charlie2's RWA tokens ---");
    try {
        const charlieAccount = await server.getAccount(charlie);
        const rwaContract = new Contract(CONTRACTS.RwaToken);
        const approveOp = rwaContract.call(
            "approve",
            new Address(charlie).toScVal(),
            new Address(CONTRACTS.Issuer).toScVal(),
            nativeToScVal(rwaAmount, { type: "i128" }),
            xdr.ScVal.scvU32(4000000)
        );
        let approveTx = new TransactionBuilder(charlieAccount, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
            .addOperation(approveOp).setTimeout(60).build();
        approveTx = await server.prepareTransaction(approveTx);
        approveTx.sign(charlieKeypair);
        const sentApprove = await server.sendTransaction(approveTx);
        await waitForTx(server, sentApprove.hash);
        console.log(`🎉 Approval succeeded!`);
    } catch (err: any) {
        console.error("Approval failed:", err);
        return;
    }

    // Step 4: Charlie2 deposits Franklin tokens to Issuer contract to get USST
    console.log("\n--- Step 4: Charlie2 depositing RWA tokens to Issuer contract ---");
    try {
        const charlieAccount = await server.getAccount(charlie);
        const issuerContract = new Contract(CONTRACTS.Issuer);
        const depositOp = issuerContract.call(
            "deposit",
            new Address(charlie).toScVal(),
            nativeToScVal(rwaAmount, { type: "u128" }),
            xdr.ScVal.scvVoid()
        );
        let depositTx = new TransactionBuilder(charlieAccount, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
            .addOperation(depositOp).setTimeout(60).build();
        depositTx = await server.prepareTransaction(depositTx);
        depositTx.sign(charlieKeypair);
        const sentDeposit = await server.sendTransaction(depositTx);
        const res = await waitForTx(server, sentDeposit.hash);
        console.log(`🎉 Deposit succeeded! Confirmed in ledger ${res.ledger}`);
    } catch (err: any) {
        console.error("Deposit failed:", err);
        return;
    }

    // Step 5: Charlie2 transfers USST to Dave
    console.log("\n--- Step 5: Charlie2 transferring USST to Dave ---");
    const usstTransferAmount = 100000000000000000000n; // 100 USST tokens (18 decimals)
    try {
        const charlieAccount = await server.getAccount(charlie);
        const usstContract = new Contract(CONTRACTS.UsstToken);
        const transferOp = usstContract.call(
            "transfer",
            new Address(charlie).toScVal(),
            new Address(dave).toScVal(),
            nativeToScVal(usstTransferAmount, { type: "i128" })
        );
        let transferTx = new TransactionBuilder(charlieAccount, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
            .addOperation(transferOp).setTimeout(60).build();
        transferTx = await server.prepareTransaction(transferTx);
        transferTx.sign(charlieKeypair);
        const sentTransfer = await server.sendTransaction(transferTx);
        const res = await waitForTx(server, sentTransfer.hash);
        console.log(`🎉 USST Transfer succeeded! Confirmed in ledger ${res.ledger}`);
    } catch (err: any) {
        console.error("USST Transfer failed:", err);
        return;
    }

    console.log("\n--- Step 6: Waiting 10 seconds for the sync indexers to process the state change ---");
    await new Promise(resolve => setTimeout(resolve, 10000));

    console.log("\n--- Step 7: Querying /v1/holders API ---");
    try {
        const holdersRes = await queryHolders();
        console.log("Holders API response for Dave (Receiver):");
        const daveHoldings = holdersRes.rows.filter((row: any) => row.account === dave);
        console.log(JSON.stringify(daveHoldings, null, 2));
        
        console.log("\nHolders API response for Charlie2 (Sender):");
        const charlieHoldings = holdersRes.rows.filter((row: any) => row.account === charlie);
        console.log(JSON.stringify(charlieHoldings, null, 2));

        if (daveHoldings.length > 0) {
            console.log("\n🎉 SUCCESS: Dave is successfully visible in the holder list with non-null address!");
        } else {
            console.log("\n❌ FAILURE: Dave is not in the holder list.");
        }
    } catch (err: any) {
        console.error("Querying holders failed:", err.message);
    }
}

main().catch(console.error);
