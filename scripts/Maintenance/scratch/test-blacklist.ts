import { Keypair, Address, TransactionBuilder, Contract, nativeToScVal, Networks } from "@stellar/stellar-sdk";
import { rpc } from "@stellar/stellar-sdk";
import { loadConfig } from "../src/config";

const ADMIN_SECRET = "SCTV3GL5KVKO7AOYDW42X3YTA36DVVL3VRSTUDSLTSHPO2KUHFNFFZGT";
const USST_TOKEN = "CCKGTDEHLT2VXXYS5N5MEV2CY4O7RV7SA32ST7IR4JITELTRIUZZ6MFU";
const NETWORK_PASSPHRASE = Networks.TESTNET;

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

async function main() {
    process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0";
    const config = loadConfig();
    const server = new rpc.Server(config.rpcUrl);

    const adminKeypair = Keypair.fromSecret(ADMIN_SECRET);
    const adminAddress = adminKeypair.publicKey();

    const targetKeypair = Keypair.random();
    const targetAddress = targetKeypair.publicKey();

    console.log(`Admin address (LIST_MANAGER): ${adminAddress}`);
    console.log(`Target account to blacklist/whitelist: ${targetAddress}`);

    const contract = new Contract(USST_TOKEN);

    // 1. BLACKLIST
    console.log("\n--- Step 1: Enabling blacklist for target... ---");
    const blacklistOp = contract.call(
        "enable_blacklist",
        new Address(adminAddress).toScVal(),
        new Address(targetAddress).toScVal()
    );

    let account = await server.getAccount(adminAddress);
    let tx1 = new TransactionBuilder(account, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
        .addOperation(blacklistOp)
        .setTimeout(60)
        .build();

    tx1 = await server.prepareTransaction(tx1);
    tx1.sign(adminKeypair);
    console.log("Submitting blacklist transaction...");
    const sent1 = await server.sendTransaction(tx1);
    console.log(`Submitted. Hash: ${sent1.hash}`);
    const res1 = await waitForTx(server, sent1.hash);
    console.log(`🎉 Target blacklisted in ledger: ${res1.ledger}`);

    // Wait a short time
    console.log("Waiting 5 seconds...");
    await new Promise(resolve => setTimeout(resolve, 5000));

    // 2. UNBLACKLIST (WHITELIST)
    console.log("\n--- Step 2: Disabling blacklist for target... ---");
    const whitelistOp = contract.call(
        "disable_blacklist",
        new Address(adminAddress).toScVal(),
        new Address(targetAddress).toScVal()
    );

    account = await server.getAccount(adminAddress);
    let tx2 = new TransactionBuilder(account, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
        .addOperation(whitelistOp)
        .setTimeout(60)
        .build();

    tx2 = await server.prepareTransaction(tx2);
    tx2.sign(adminKeypair);
    console.log("Submitting whitelist transaction...");
    const sent2 = await server.sendTransaction(tx2);
    console.log(`Submitted. Hash: ${sent2.hash}`);
    const res2 = await waitForTx(server, sent2.hash);
    console.log(`🎉 Target whitelisted in ledger: ${res2.ledger}`);

    console.log("\nTest completed successfully!");
    console.log(`Blacklist Tx: ${sent1.hash} (Ledger ${res1.ledger})`);
    console.log(`Whitelist Tx: ${sent2.hash} (Ledger ${res2.ledger})`);
}

main().catch(console.error);
