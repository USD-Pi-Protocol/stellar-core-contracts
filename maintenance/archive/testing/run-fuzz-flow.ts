import {
    Keypair, Address, TransactionBuilder, Contract,
    nativeToScVal, Networks, scValToNative, xdr
} from "@stellar/stellar-sdk";
import { rpc } from "@stellar/stellar-sdk";
import { loadConfig } from "../../src/config/config";
import https from "https";

const ALICE_SECRET = "SCTV3GL5KVKO7AOYDW42X3YTA36DVVL3VRSTUDSLTSHPO2KUHFNFFZGT";
const NETWORK_PASSPHRASE = Networks.TESTNET;

// Contracts (Tag: indexing)
const CONTRACTS = {
    UsstToken: "CCKGTDEHLT2VXXYS5N5MEV2CY4O7RV7SA32ST7IR4JITELTRIUZZ6MFU",
    YldToken: "CDCUSDOREN2RZAVAHYXRCGV4KTXKAOTFZMCMZ33USZHVEFE2UK24GWLA",
    Issuer: "CBY56LQZ3RHIODXWILE5BGZOMPYKQH3LPWDJI4HVWZS4JR4ITWA4JU4Y",
    MockRwaOracle: "CBR4LSJLMEFOM2VZLOMUWOHCRUQACHWJLLO4J5P7USJHJSDCTDOEYVLF",
    YieldDistributor: "CB4JMPI7RHDH6SW6LRR4MRRX2QAN5ZZYAGT5DXRFXNAAYI6PBXTGRH7R",
    RwaToken: "CBLF2GHBIBQZS4AJGPH2A34LBINP23EUHHW4CBYUJWPE7LD4GUG7ELCB",
    RegisterContract: "CD4KIQBP57CMQKFIA64OXYWYZDDW5MC5MKBHSFB6GAO6I5W6LKSGIXDC"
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
    
    // Alice (Admin / Minter)
    const aliceKeypair = Keypair.fromSecret(ALICE_SECRET);
    const alice = aliceKeypair.publicKey();
    console.log(`Alice (Admin): ${alice}`);

    // Generate Bob
    const bobKeypair = Keypair.random();
    const bob = bobKeypair.publicKey();
    console.log(`Bob (User): ${bob}`);
    console.log(`Secret key: ${bobKeypair.secret()}`);

    // Step 1: Fund Bob
    console.log("\n--- Step 1: Funding Bob's account via Friendbot ---");
    await fundAccount(bob);
    console.log("Bob funded successfully!");

    // Get latest ledger as start ledger for indexing
    const startLedger = (await server.getLatestLedger()).sequence;
    console.log(`Start Ledger for indexing: ${startLedger}`);

    // Step 1.2: Grant Alice MINTER_ROLE on RwaToken
    console.log("\n--- Step 1.2: Granting MINTER_ROLE to Alice on RwaToken ---");
    try {
        const aliceAccount = await server.getAccount(alice);
        const rwaContract = new Contract(CONTRACTS.RwaToken);
        const grantOp = rwaContract.call(
            "grant_role",
            new Address(alice).toScVal(),
            new Address(alice).toScVal(),
            nativeToScVal("MINTER_ROLE", { type: "string" })
        );
        let grantTx = new TransactionBuilder(aliceAccount, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
            .addOperation(grantOp).setTimeout(60).build();
        grantTx = await server.prepareTransaction(grantTx);
        grantTx.sign(aliceKeypair);
        const sentGrant = await server.sendTransaction(grantTx);
        const res = await waitForTx(server, sentGrant.hash);
        console.log(`🎉 MINTER_ROLE granted to Alice! Confirmed in ledger ${res.ledger}`);
    } catch (err: any) {
        console.error("Granting MINTER_ROLE failed:", err);
        return;
    }

    // Step 1.3: Grant Alice YIELD_DISTRIBUTOR_ROLE on Issuer
    console.log("\n--- Step 1.3: Granting YIELD_DISTRIBUTOR_ROLE to Alice on Issuer ---");
    try {
        const aliceAccount = await server.getAccount(alice);
        const issuerContract = new Contract(CONTRACTS.Issuer);
        const grantOp = issuerContract.call(
            "grant_role",
            new Address(alice).toScVal(),
            new Address(alice).toScVal(),
            nativeToScVal("YIELD_DISTRIBUTOR_ROLE", { type: "string" })
        );
        let grantTx = new TransactionBuilder(aliceAccount, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
            .addOperation(grantOp).setTimeout(60).build();
        grantTx = await server.prepareTransaction(grantTx);
        grantTx.sign(aliceKeypair);
        const sentGrant = await server.sendTransaction(grantTx);
        const res = await waitForTx(server, sentGrant.hash);
        console.log(`🎉 YIELD_DISTRIBUTOR_ROLE granted to Alice! Confirmed in ledger ${res.ledger}`);
    } catch (err: any) {
        console.error("Granting YIELD_DISTRIBUTOR_ROLE failed:", err);
        return;
    }

    // Step 1.5: Set RWA Price to 1,000,000,000 (initial) on MockRwaOracle
    console.log("\n--- Step 1.5: Setting initial RWA Price to 1,000,000,000 ---");
    try {
        const aliceAccount = await server.getAccount(alice);
        const oracleContract = new Contract(CONTRACTS.MockRwaOracle);
        const priceOp = oracleContract.call(
            "set_price_data",
            nativeToScVal(1000000000n, { type: "u128" })
        );
        let priceTx = new TransactionBuilder(aliceAccount, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
            .addOperation(priceOp).setTimeout(60).build();
        priceTx = await server.prepareTransaction(priceTx);
        priceTx.sign(aliceKeypair);
        const sentPrice = await server.sendTransaction(priceTx);
        const res = await waitForTx(server, sentPrice.hash);
        console.log(`🎉 Initial price set! Confirmed in ledger ${res.ledger}`);
    } catch (err: any) {
        console.error("Setting initial price failed:", err);
        return;
    }

    // Step 2: Mint RWA tokens (Franklin) to Bob using Alice's key
    console.log("\n--- Step 2: Minting Franklin RWA tokens to Bob ---");
    const rwaAmount = 10000000000n; // 10,000 tokens (assuming 6 decimals)
    try {
        const aliceAccount = await server.getAccount(alice);
        const rwaContract = new Contract(CONTRACTS.RwaToken);
        const mintOp = rwaContract.call(
            "mint",
            new Address(alice).toScVal(),
            new Address(bob).toScVal(),
            nativeToScVal(rwaAmount, { type: "u128" })
        );
        let mintTx = new TransactionBuilder(aliceAccount, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
            .addOperation(mintOp).setTimeout(60).build();
        console.log("Simulating mint...");
        mintTx = await server.prepareTransaction(mintTx);
        mintTx.sign(aliceKeypair);
        console.log("Submitting mint...");
        const sentMint = await server.sendTransaction(mintTx);
        console.log(`Status: ${sentMint.status}, Hash: ${sentMint.hash}`);
        const res = await waitForTx(server, sentMint.hash);
        console.log(`🎉 Mint succeeded! Confirmed in ledger ${res.ledger}`);
    } catch (err: any) {
        console.error("Minting failed:", err);
        return;
    }

    // Step 3: Approve Issuer to spend Bob's Franklin tokens
    console.log("\n--- Step 3: Approving Issuer to spend Bob's RWA tokens ---");
    try {
        const bobAccount = await server.getAccount(bob);
        const rwaContract = new Contract(CONTRACTS.RwaToken);
        const approveOp = rwaContract.call(
            "approve",
            new Address(bob).toScVal(),
            new Address(CONTRACTS.Issuer).toScVal(),
            nativeToScVal(rwaAmount, { type: "i128" }),
            xdr.ScVal.scvU32(4000000)
        );
        let approveTx = new TransactionBuilder(bobAccount, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
            .addOperation(approveOp).setTimeout(60).build();
        console.log("Simulating approval...");
        approveTx = await server.prepareTransaction(approveTx);
        approveTx.sign(bobKeypair);
        console.log("Submitting approval...");
        const sentApprove = await server.sendTransaction(approveTx);
        console.log(`Status: ${sentApprove.status}, Hash: ${sentApprove.hash}`);
        const res = await waitForTx(server, sentApprove.hash);
        console.log(`🎉 Approval succeeded! Confirmed in ledger ${res.ledger}`);
    } catch (err: any) {
        console.error("Approval failed:", err);
        return;
    }

    // Step 4: Bob deposits Franklin tokens to Issuer contract
    console.log("\n--- Step 4: Bob depositing RWA tokens to Issuer contract ---");
    let yldTokenId: number = 0;
    try {
        const bobAccount = await server.getAccount(bob);
        const issuerContract = new Contract(CONTRACTS.Issuer);
        const depositOp = issuerContract.call(
            "deposit",
            new Address(bob).toScVal(),
            nativeToScVal(rwaAmount, { type: "u128" }),
            xdr.ScVal.scvVoid()
        );
        let depositTx = new TransactionBuilder(bobAccount, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
            .addOperation(depositOp).setTimeout(60).build();
        console.log("Simulating deposit...");
        const sim = await server.simulateTransaction(depositTx);
        if (rpc.Api.isSimulationError(sim)) {
            throw new Error(`Deposit simulation failed: ${sim.error}`);
        }
        const retval = (sim as rpc.Api.SimulateTransactionSuccessResponse).result?.retval;
        if (retval) {
            yldTokenId = scValToNative(retval);
            console.log(`Deposit simulation returned NFT Token ID: ${yldTokenId}`);
        }
        depositTx = await server.prepareTransaction(depositTx);
        depositTx.sign(bobKeypair);
        console.log("Submitting deposit...");
        const sentDeposit = await server.sendTransaction(depositTx);
        console.log(`Status: ${sentDeposit.status}, Hash: ${sentDeposit.hash}`);
        const res = await waitForTx(server, sentDeposit.hash);
        console.log(`🎉 Deposit succeeded! Confirmed in ledger ${res.ledger}`);
    } catch (err: any) {
        console.error("Deposit failed:", err);
        return;
    }

    // Step 5: Simulate/Perform withdraw (expect failure due to lockup duration)
    console.log("\n--- Step 5: Bob attempting to withdraw immediately (expecting YieldDurationNotReached failure) ---");
    try {
        const bobAccount = await server.getAccount(bob);
        const issuerContract = new Contract(CONTRACTS.Issuer);
        const withdrawOp = issuerContract.call(
            "withdraw",
            new Address(bob).toScVal(),
            nativeToScVal(yldTokenId, { type: "u32" }),
            xdr.ScVal.scvVoid()
        );
        let withdrawTx = new TransactionBuilder(bobAccount, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
            .addOperation(withdrawOp).setTimeout(60).build();
        console.log("Simulating withdraw...");
        const sim = await server.simulateTransaction(withdrawTx);
        if (rpc.Api.isSimulationError(sim)) {
            console.log(`✅ Withdraw simulation failed as expected: ${sim.error}`);
        } else {
            console.log("❌ Withdraw simulation succeeded, but was expected to fail because yield duration has not elapsed!");
        }
    } catch (err: any) {
        console.log(`✅ Catch block: Withdraw failed as expected: ${err.message}`);
    }

    // Step 6: Set RWA Price to a higher value (1,200,000,000) on MockRwaOracle using Alice's key
    console.log("\n--- Step 6: Setting RWA Price to a higher value (1,200,000,000) ---");
    try {
        const aliceAccount = await server.getAccount(alice);
        const oracleContract = new Contract(CONTRACTS.MockRwaOracle);
        const priceOp = oracleContract.call(
            "set_price_data",
            nativeToScVal(1200000000n, { type: "u128" })
        );
        let priceTx = new TransactionBuilder(aliceAccount, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
            .addOperation(priceOp).setTimeout(60).build();
        console.log("Simulating price set...");
        priceTx = await server.prepareTransaction(priceTx);
        priceTx.sign(aliceKeypair);
        console.log("Submitting price set...");
        const sentPrice = await server.sendTransaction(priceTx);
        const res = await waitForTx(server, sentPrice.hash);
        console.log(`🎉 Price set to 1,200,000,000! Confirmed in ledger ${res.ledger}`);
    } catch (err: any) {
        console.error("Setting price failed:", err);
        return;
    }

    // Step 6.5: Grant REGISTER_ROLE to Alice and set yield duration to 0
    console.log("\n--- Step 6.5: Granting REGISTER_ROLE and updating yield duration to 0 ---");
    try {
        const aliceAccount = await server.getAccount(alice);
        const registerContract = new Contract(CONTRACTS.RegisterContract);
        
        // Grant REGISTER_ROLE to Alice
        const grantOp = registerContract.call(
            "grant_role",
            new Address(alice).toScVal(),
            new Address(alice).toScVal(),
            nativeToScVal("REGISTER_ROLE", { type: "string" })
        );
        let grantTx = new TransactionBuilder(aliceAccount, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
            .addOperation(grantOp).setTimeout(60).build();
        grantTx = await server.prepareTransaction(grantTx);
        grantTx.sign(aliceKeypair);
        const sentGrant = await server.sendTransaction(grantTx);
        await waitForTx(server, sentGrant.hash);
        console.log("🎉 REGISTER_ROLE granted to Alice!");

        // Set duration and yield_duration = 0
        const aliceAccountUpdated = await server.getAccount(alice);
        const setDurationOp = registerContract.call(
            "set_durations",
            new Address(alice).toScVal(),
            nativeToScVal(1n, { type: "u64" }), // asset id 1
            nativeToScVal(2592000n, { type: "u64" }), // duration
            nativeToScVal(0n, { type: "u64" }) // yield_duration = 0
        );
        let setDurationTx = new TransactionBuilder(aliceAccountUpdated, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
            .addOperation(setDurationOp).setTimeout(60).build();
        setDurationTx = await server.prepareTransaction(setDurationTx);
        setDurationTx.sign(aliceKeypair);
        const sentSetDuration = await server.sendTransaction(setDurationTx);
        const res = await waitForTx(server, sentSetDuration.hash);
        console.log(`🎉 Yield duration updated to 0! Confirmed in ledger ${res.ledger}`);
    } catch (err: any) {
        console.error("Updating yield duration failed:", err);
        return;
    }

    // Step 7: Distribute yield using Alice's key
    console.log("\n--- Step 7: Distributing yield ---");
    try {
        const aliceAccount = await server.getAccount(alice);
        const issuerContract = new Contract(CONTRACTS.Issuer);
        const distOp = issuerContract.call(
            "distribute_yield",
            new Address(alice).toScVal()
        );
        let distTx = new TransactionBuilder(aliceAccount, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
            .addOperation(distOp).setTimeout(60).build();
        console.log("Simulating distribute yield...");
        distTx = await server.prepareTransaction(distTx);
        distTx.sign(aliceKeypair);
        console.log("Submitting distribute yield...");
        const sentDist = await server.sendTransaction(distTx);
        const res = await waitForTx(server, sentDist.hash);
        console.log(`🎉 Yield distributed! Confirmed in ledger ${res.ledger}`);
    } catch (err: any) {
        console.error("Distributing yield failed:", err);
        return;
    }

    // Step 8: Bob claims yield from YieldDistributor
    console.log("\n--- Step 8: Bob claiming yield ---");
    try {
        const bobAccount = await server.getAccount(bob);
        const distributorContract = new Contract(CONTRACTS.YieldDistributor);
        const claimOp = distributorContract.call(
            "claim",
            new Address(bob).toScVal(),
            nativeToScVal(BigInt(yldTokenId), { type: "u64" })
        );
        let claimTx = new TransactionBuilder(bobAccount, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
            .addOperation(claimOp).setTimeout(60).build();
        console.log("Simulating claim...");
        claimTx = await server.prepareTransaction(claimTx);
        claimTx.sign(bobKeypair);
        console.log("Submitting claim...");
        const sentClaim = await server.sendTransaction(claimTx);
        const res = await waitForTx(server, sentClaim.hash);
        console.log(`🎉 Claim succeeded! Confirmed in ledger ${res.ledger}`);
    } catch (err: any) {
        console.error("Claim failed:", err);
        return;
    }

    console.log("\n=============================================");
    console.log("🎉 All steps of the flow executed successfully!");
    console.log(`Start ledger of the flow: ${startLedger}`);
    console.log(`Please run the indexer from this ledger to capture all events:`);
    console.log(`npx ts-node run-debug-indexer.ts --from-ledger ${startLedger}`);
    console.log("=============================================");
}

main().catch(console.error);
