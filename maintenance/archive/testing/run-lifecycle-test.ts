import {
    Keypair, Address, TransactionBuilder, Contract,
    nativeToScVal, Networks, scValToNative, xdr
} from "@stellar/stellar-sdk";
import { rpc } from "@stellar/stellar-sdk";
import { loadConfig } from "../../src/config/config";
import { Repository } from "../../src/db/db";
import https from "https";

const ALICE_SECRET = "SCTV3GL5KVKO7AOYDW42X3YTA36DVVL3VRSTUDSLTSHPO2KUHFNFFZGT";
const NETWORK_PASSPHRASE = Networks.TESTNET;

const CONTRACTS = {
    UsstToken: "CCKGTDEHLT2VXXYS5N5MEV2CY4O7RV7SA32ST7IR4JITELTRIUZZ6MFU",
    Issuer: "CBY56LQZ3RHIODXWILE5BGZOMPYKQH3LPWDJI4HVWZS4JR4ITWA4JU4Y",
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

async function main() {
    process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0";
    const config = loadConfig();
    const server = new rpc.Server(config.rpcUrl);
    const repo = new Repository(config.databaseUrl);

    try {
        const startLedger = (await server.getLatestLedger()).sequence;
        console.log(`=== Starting Event Lifecycle Test ===`);
        console.log(`Starting Ledger: ${startLedger}`);

        const adminSecret = "SCTV3GL5KVKO7AOYDW42X3YTA36DVVL3VRSTUDSLTSHPO2KUHFNFFZGT";
        const aliceKeypair = Keypair.fromSecret(adminSecret);
        const alice = aliceKeypair.publicKey();

        const testUserKeypair = Keypair.random();
        const testUser = testUserKeypair.publicKey();
        const testSpenderKeypair = Keypair.random();
        const testSpender = testSpenderKeypair.publicKey();
        const testReceiverKeypair = Keypair.random();
        const testReceiver = testReceiverKeypair.publicKey();

        console.log(`testUser: ${testUser}`);
        console.log(`testSpender: ${testSpender}`);
        console.log(`testReceiver: ${testReceiver}`);

        console.log("\n--- Funding Test Accounts ---");
        await fundAccount(testUser);
        await fundAccount(testSpender);
        await fundAccount(testReceiver);
        console.log("Accounts funded successfully!");

        const usstContract = new Contract(CONTRACTS.UsstToken);

        // 1. Access Control: Grant and Revoke MINTER_ROLE
        console.log("\n--- Granting MINTER_ROLE to testUser ---");
        const aliceAccount1 = await server.getAccount(alice);
        const grantOp = usstContract.call(
            "grant_role",
            new Address(alice).toScVal(),
            new Address(testUser).toScVal(),
            nativeToScVal("MINTER_ROLE", { type: "string" })
        );
        let grantTx = new TransactionBuilder(aliceAccount1, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
            .addOperation(grantOp).setTimeout(60).build();
        grantTx = await server.prepareTransaction(grantTx);
        grantTx.sign(aliceKeypair);
        let sentTx = await server.sendTransaction(grantTx);
        await waitForTx(server, sentTx.hash);
        console.log("🎉 MINTER_ROLE granted!");

        console.log("\n--- Revoking MINTER_ROLE from testUser ---");
        const aliceAccount2 = await server.getAccount(alice);
        const revokeOp = usstContract.call(
            "revoke_role",
            new Address(alice).toScVal(),
            new Address(testUser).toScVal(),
            nativeToScVal("MINTER_ROLE", { type: "string" })
        );
        let revokeTx = new TransactionBuilder(aliceAccount2, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
            .addOperation(revokeOp).setTimeout(60).build();
        revokeTx = await server.prepareTransaction(revokeTx);
        revokeTx.sign(aliceKeypair);
        sentTx = await server.sendTransaction(revokeTx);
        await waitForTx(server, sentTx.hash);
        console.log("🎉 MINTER_ROLE revoked!");

        // 2. Blacklist: Enable and Disable
        console.log("\n--- Granting LIST_MANAGER_ROLE to Alice ---");
        const aliceAccount3 = await server.getAccount(alice);
        const grantListManagerOp = usstContract.call(
            "grant_role",
            new Address(alice).toScVal(),
            new Address(alice).toScVal(),
            nativeToScVal("LIST_MANAGER_ROLE", { type: "string" })
        );
        let grantListManagerTx = new TransactionBuilder(aliceAccount3, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
            .addOperation(grantListManagerOp).setTimeout(60).build();
        grantListManagerTx = await server.prepareTransaction(grantListManagerTx);
        grantListManagerTx.sign(aliceKeypair);
        sentTx = await server.sendTransaction(grantListManagerTx);
        await waitForTx(server, sentTx.hash);
        console.log("🎉 LIST_MANAGER_ROLE granted to Alice!");

        console.log("\n--- Blacklisting testUser ---");
        const aliceAccount4 = await server.getAccount(alice);
        const blacklistOp = usstContract.call(
            "enable_blacklist",
            new Address(alice).toScVal(),
            new Address(testUser).toScVal()
        );
        let blacklistTx = new TransactionBuilder(aliceAccount4, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
            .addOperation(blacklistOp).setTimeout(60).build();
        blacklistTx = await server.prepareTransaction(blacklistTx);
        blacklistTx.sign(aliceKeypair);
        sentTx = await server.sendTransaction(blacklistTx);
        await waitForTx(server, sentTx.hash);
        console.log("🎉 testUser blacklisted!");

        console.log("\n--- Unblacklisting testUser ---");
        const aliceAccount5 = await server.getAccount(alice);
        const unblacklistOp = usstContract.call(
            "disable_blacklist",
            new Address(alice).toScVal(),
            new Address(testUser).toScVal()
        );
        let unblacklistTx = new TransactionBuilder(aliceAccount5, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
            .addOperation(unblacklistOp).setTimeout(60).build();
        unblacklistTx = await server.prepareTransaction(unblacklistTx);
        unblacklistTx.sign(aliceKeypair);
        sentTx = await server.sendTransaction(unblacklistTx);
        await waitForTx(server, sentTx.hash);
        console.log("🎉 testUser unblacklisted!");

        // 3. Token Operations: Mint, Transfer, Burn, Approve, Revoke Allowance
        console.log("\n--- Granting MINTER_ROLE to Alice ---");
        const aliceAccount6 = await server.getAccount(alice);
        const grantMinterOp = usstContract.call(
            "grant_role",
            new Address(alice).toScVal(),
            new Address(alice).toScVal(),
            nativeToScVal("MINTER_ROLE", { type: "string" })
        );
        let grantMinterTx = new TransactionBuilder(aliceAccount6, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
            .addOperation(grantMinterOp).setTimeout(60).build();
        grantMinterTx = await server.prepareTransaction(grantMinterTx);
        grantMinterTx.sign(aliceKeypair);
        sentTx = await server.sendTransaction(grantMinterTx);
        await waitForTx(server, sentTx.hash);
        console.log("🎉 MINTER_ROLE granted to Alice!");

        console.log("\n--- Minting 1000 USST to testUser ---");
        const mintAmount = 1000000000000000000000n; // 1,000 tokens (18 decimals)
        const aliceAccount7 = await server.getAccount(alice);
        const mintOp = usstContract.call(
            "mint",
            new Address(alice).toScVal(),
            new Address(testUser).toScVal(),
            nativeToScVal(mintAmount, { type: "u128" })
        );
        let mintTx = new TransactionBuilder(aliceAccount7, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
            .addOperation(mintOp).setTimeout(60).build();
        mintTx = await server.prepareTransaction(mintTx);
        mintTx.sign(aliceKeypair);
        sentTx = await server.sendTransaction(mintTx);
        await waitForTx(server, sentTx.hash);
        console.log("🎉 1000 USST minted to testUser!");

        console.log("\n--- Transferring 400 USST (partial balance) to testReceiver ---");
        const partialAmount = 400000000000000000000n; // 400 tokens
        const testUserAccount1 = await server.getAccount(testUser);
        const transferOp1 = usstContract.call(
            "transfer",
            new Address(testUser).toScVal(),
            new Address(testReceiver).toScVal(),
            nativeToScVal(partialAmount, { type: "i128" })
        );
        let transferTx1 = new TransactionBuilder(testUserAccount1, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
            .addOperation(transferOp1).setTimeout(60).build();
        transferTx1 = await server.prepareTransaction(transferTx1);
        transferTx1.sign(testUserKeypair);
        sentTx = await server.sendTransaction(transferTx1);
        await waitForTx(server, sentTx.hash);
        console.log("🎉 400 USST transferred!");

        console.log("\n--- Transferring 600 USST (remaining full balance) to testReceiver ---");
        const fullAmount = 600000000000000000000n; // 600 tokens
        const testUserAccount2 = await server.getAccount(testUser);
        const transferOp2 = usstContract.call(
            "transfer",
            new Address(testUser).toScVal(),
            new Address(testReceiver).toScVal(),
            nativeToScVal(fullAmount, { type: "i128" })
        );
        let transferTx2 = new TransactionBuilder(testUserAccount2, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
            .addOperation(transferOp2).setTimeout(60).build();
        transferTx2 = await server.prepareTransaction(transferTx2);
        transferTx2.sign(testUserKeypair);
        sentTx = await server.sendTransaction(transferTx2);
        await waitForTx(server, sentTx.hash);
        console.log("🎉 Remaining 600 USST transferred!");

        console.log("\n--- Burning 100 USST from testReceiver ---");
        const burnAmount = 100000000000000000000n; // 100 tokens
        const testReceiverAccount = await server.getAccount(testReceiver);
        const burnOp = usstContract.call(
            "burn",
            new Address(testReceiver).toScVal(),
            nativeToScVal(burnAmount, { type: "i128" })
        );
        let burnTx = new TransactionBuilder(testReceiverAccount, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
            .addOperation(burnOp).setTimeout(60).build();
        burnTx = await server.prepareTransaction(burnTx);
        burnTx.sign(testReceiverKeypair);
        sentTx = await server.sendTransaction(burnTx);
        await waitForTx(server, sentTx.hash);
        console.log("🎉 100 USST burned!");

        console.log("\n--- Approving 500 USST allowance from testUser to testSpender ---");
        const allowanceAmount = 500000000000000000000n; // 500 tokens
        const testUserAccount3 = await server.getAccount(testUser);
        const approveOp = usstContract.call(
            "approve",
            new Address(testUser).toScVal(),
            new Address(testSpender).toScVal(),
            nativeToScVal(allowanceAmount, { type: "i128" }),
            xdr.ScVal.scvU32(4000000)
        );
        let approveTx = new TransactionBuilder(testUserAccount3, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
            .addOperation(approveOp).setTimeout(60).build();
        approveTx = await server.prepareTransaction(approveTx);
        approveTx.sign(testUserKeypair);
        sentTx = await server.sendTransaction(approveTx);
        await waitForTx(server, sentTx.hash);
        console.log("🎉 500 USST allowance approved!");

        console.log("\n--- Revoking allowance from testUser to testSpender ---");
        const testUserAccount4 = await server.getAccount(testUser);
        const revokeAllowanceOp = usstContract.call(
            "approve",
            new Address(testUser).toScVal(),
            new Address(testSpender).toScVal(),
            nativeToScVal(0n, { type: "i128" }),
            xdr.ScVal.scvU32(4000000)
        );
        let revokeAllowanceTx = new TransactionBuilder(testUserAccount4, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
            .addOperation(revokeAllowanceOp).setTimeout(60).build();
        revokeAllowanceTx = await server.prepareTransaction(revokeAllowanceTx);
        revokeAllowanceTx.sign(testUserKeypair);
        sentTx = await server.sendTransaction(revokeAllowanceTx);
        const finalRes = await waitForTx(server, sentTx.hash);
        console.log(`🎉 Allowance revoked! Confirmed in ledger ${finalRes.ledger}`);

        const endLedger = finalRes.ledger;
        console.log(`\n=== All Transactions Complete! ===`);
        console.log(`Ledger range: ${startLedger} to ${endLedger}`);

    } finally {
        await repo.close();
    }
}
main().catch(console.error);
