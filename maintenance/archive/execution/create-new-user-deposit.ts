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
    
    // Alice (Admin / Minter)
    const aliceKeypair = Keypair.fromSecret(ALICE_SECRET);
    const alice = aliceKeypair.publicKey();
    console.log(`Alice (Admin): ${alice}`);

    // Generate Charlie (New User)
    const charlieKeypair = Keypair.random();
    const charlie = charlieKeypair.publicKey();
    console.log(`Charlie (New User): ${charlie}`);

    // Step 1: Fund Charlie
    console.log("\n--- Step 1: Funding Charlie's account via Friendbot ---");
    await fundAccount(charlie);
    console.log("Charlie funded successfully!");

    // Step 2: Mint RWA tokens (Franklin) to Charlie using Alice's key
    console.log("\n--- Step 2: Minting Franklin RWA tokens to Charlie ---");
    const rwaAmount = 5000000000n; // 5,000 tokens (assuming 6 decimals)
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

    // Step 3: Approve Issuer to spend Charlie's Franklin tokens
    console.log("\n--- Step 3: Approving Issuer to spend Charlie's RWA tokens ---");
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

    // Step 4: Charlie deposits Franklin tokens to Issuer contract
    console.log("\n--- Step 4: Charlie depositing RWA tokens to Issuer contract ---");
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

    console.log("\n--- Step 5: Waiting 10 seconds for the indexers to index the new state ---");
    await new Promise(resolve => setTimeout(resolve, 10000));

    console.log("\n--- Step 6: Querying /v1/holders API ---");
    try {
        const holdersRes = await queryHolders();
        console.log("Holders API response:");
        const userHoldings = holdersRes.rows.filter((row: any) => row.account === charlie);
        console.log(JSON.stringify(userHoldings, null, 2));
        if (userHoldings.length > 0) {
            console.log("\n🎉 SUCCESS: Charlie is successfully visible in the holder list!");
        } else {
            console.log("\n❌ FAILURE: Charlie is not in the holder list.");
        }
    } catch (err: any) {
        console.error("Querying holders failed:", err.message);
    }
}

main().catch(console.error);
