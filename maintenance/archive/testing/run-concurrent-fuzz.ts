import {
    Keypair, Address, TransactionBuilder, Contract,
    nativeToScVal, Networks, scValToNative, xdr
} from "@stellar/stellar-sdk";
import { rpc } from "@stellar/stellar-sdk";
import { loadConfig } from "../../src/config/config";
import * as fs from "fs";
import * as https from "https";

const ALICE_SECRET = "SCTV3GL5KVKO7AOYDW42X3YTA36DVVL3VRSTUDSLTSHPO2KUHFNFFZGT";

// Using the stbl-testnet deployments
const CONTRACTS = {
    Register: "CBBQOVF7ET3BGMH44HY6ASC6HJ2OUM253CFPND4ZSUFL73VGIQ2OFGZL",
    Core: "CCLBELZN3UWUOQHKPDH7FAJA4NBE5LSM6VASL76PPZEG2WI2PWNFBUQU",
    Usst: "CBBEVVUUT3FXRN434AE23KLDLBPZFD75US5GHH6GFD6X6WAOEFOU5PCD",
    YldNft: "CDCGTOO4PVKSDAHISS5SRIE2F4UEQFK656YHPDJL7Z7PUX3AOIFYOE4B",
    
    Issuer1: "CDL5YIKNICWRW4K7W3GNMQPB7VWNUVF2DZWI4G6NBGEA5RAVNDPAQ55G",
    Issuer2: "CAZZZLEEDC7VQFCMQOVG4OJV62WYKK2ACR2RNBE2T4KFYGHTCPT3RAY4",
    Issuer3: "CBM4SAH5XIRURCMYCKRIOANIYV2547OT323XGMOFTRHLBEQENFM27VHC",
    Issuer4: "CCLE5DBAXDB7T4VXACUWMM4HCM2ZWVBL55D7VM5STQCRA4B3CZEXCRXM",
    
    Usdy: "CBAX3ONV37WHSEUM4TOM3CZOPHNYDZXYSOQNCMK2DJB4YG2WQFFBEFIV",
    Benji: "CCWNM3F6256F6QMBGD5DQVKCI2DSA2PSNKGUWJPJ73GJX2FRMWGYIRHU",
    
    Dist1: "CBK46N57MW4WMWZF7CBXC3PQRRPPFJHI3XT6O6ACMDBF6Q5SD7H3KSDG",
    Dist2: "CCAQK3ACXEFODEWJWN2K3UATCCOZYFGMHTSRCCT52SEVRALEOKWK3ULO",
    Dist3: "CA6KWBXQ6XJL2SBRCIR4LFYOLFPA7M3733PLNWEI62BBR6MLPXZOUTEX",
    Dist4: "CDRLBH3TCJO7I2BW7ZVJIITZJKPFZA4RE5L4PUAVOC6XPYGKUGCR2LU6"
};

const CSV_FILE = "../../fuzz_test_results.csv";

async function waitForTx(server: rpc.Server, hash: string): Promise<any> {
    for (let attempt = 0; attempt < 30; attempt++) {
        await new Promise(resolve => setTimeout(resolve, 2000));
        const response = await server.getTransaction(hash);
        if (response.status === "SUCCESS") return response;
        if (response.status === "FAILED") {
            const xdrBase64 = (response as any).resultXdr ? (response as any).resultXdr.toXDR("base64") : "unknown";
            let diagMsg = "";
            const diagEvents = (response as any).diagnosticEventsXdr || [];
            for (const ev of diagEvents) {
                try {
                    const decoded = xdr.DiagnosticEvent.fromXDR(ev, "base64");
                    diagMsg += ` | Event: ${JSON.stringify(decoded.event().toXDR("base64"))}`;
                } catch (e) {}
            }
            throw new Error(`Transaction FAILED on-chain [tx:${hash}]: ${xdrBase64}${diagMsg}`);
        }
    }
    throw new Error(`Transaction timed out waiting for confirmation [tx:${hash}].`);
}

function fundAccountViaFriendbot(address: string): Promise<void> {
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

async function appendCsv(testId: number, suite: string, desc: string, status: string, detail: string) {
    const timestamp = new Date().toISOString().replace('T', ' ').substring(0, 19);
    const line = `${testId},"${suite}","${desc}","${status}","${detail}","${timestamp}"\n`;
    fs.appendFileSync(CSV_FILE, line);
}

async function getAccountWithRetry(server: rpc.Server, address: string, retries = 5, delay = 1000): Promise<any> {
    for (let i = 0; i < retries; i++) {
        try {
            return await server.getAccount(address);
        } catch (err: any) {
            if (i === retries - 1) throw err;
            console.warn(`getAccount failed for ${address}: ${err.message || err}. Retrying in ${delay}ms...`);
            await new Promise(resolve => setTimeout(resolve, delay));
            delay *= 2;
        }
    }
}

async function main() {
    process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0";
    const config = loadConfig();
    const server = new rpc.Server(config.rpcUrl);
    
    // Alice Keypair
    const aliceKeypair = Keypair.fromSecret(ALICE_SECRET);
    const alice = aliceKeypair.publicKey();
    console.log(`Alice (Primary Account): ${alice}`);

    // Initialize CSV file
    fs.writeFileSync(CSV_FILE, "Test ID,Test Suite,Description,Status,Tx Hash / Error,Timestamp\n");

    const concurrency = 5;
    const txPerWorker = 200;
    const totalTransactions = concurrency * txPerWorker;

    console.log(`Initializing concurrent fuzz test: ${concurrency} workers x ${txPerWorker} txs = ${totalTransactions} total txs.`);

    // Generate worker keypairs
    const workers: Keypair[] = [];
    for (let i = 0; i < concurrency; i++) {
        workers.push(Keypair.random());
    }

    // Fund workers with XLM via Friendbot
    console.log("\n--- Funding worker accounts via Friendbot ---");
    for (let i = 0; i < workers.length; i++) {
        const worker = workers[i];
        console.log(`Requesting XLM for worker ${i+1}/${workers.length}: ${worker.publicKey()}`);
        try {
            await fundAccountViaFriendbot(worker.publicKey());
            // Add a small delay between requests to avoid rate limits
            await new Promise(resolve => setTimeout(resolve, 800));
        } catch (err: any) {
            console.warn(`Friendbot request failed, retrying in 3 seconds...: ${err.message}`);
            await new Promise(resolve => setTimeout(resolve, 3000));
            await fundAccountViaFriendbot(worker.publicKey());
        }
    }
    console.log("All worker accounts funded with XLM successfully!");

    // Transfer USDY/BENJI to workers sequentially
    console.log("\n--- Minting tokens to Alice to ensure balance, then transferring to workers ---");
    const usdyContract = new Contract(CONTRACTS.Usdy);
    const benjiContract = new Contract(CONTRACTS.Benji);

    console.log("Using Alice's remaining balance to transfer to workers...");

    for (let i = 0; i < workers.length; i++) {
        const worker = workers[i];
        console.log(`Transferring to worker ${i+1}/${workers.length}: ${worker.publicKey()}`);
        
        // Transfer USDY (18 decimals)
        const aliceAccountUsdy = await getAccountWithRetry(server, alice);
        const usdyOp = usdyContract.call(
            "transfer",
            new Address(alice).toScVal(),
            new Address(worker.publicKey()).toScVal(),
            nativeToScVal(25000000n, { type: "i128" })
        );
        let usdyTx = new TransactionBuilder(aliceAccountUsdy, { fee: "100000", networkPassphrase: Networks.TESTNET })
            .addOperation(usdyOp).setTimeout(60).build();
        usdyTx = await server.prepareTransaction(usdyTx);
        usdyTx.sign(aliceKeypair);
        const sentUsdy = await server.sendTransaction(usdyTx);
        await waitForTx(server, sentUsdy.hash);

        // Transfer BENJI (7 decimals)
        const aliceAccountBenji = await getAccountWithRetry(server, alice);
        const benjiOp = benjiContract.call(
            "transfer",
            new Address(alice).toScVal(),
            new Address(worker.publicKey()).toScVal(),
            nativeToScVal(25000000n, { type: "i128" })
        );
        let benjiTx = new TransactionBuilder(aliceAccountBenji, { fee: "100000", networkPassphrase: Networks.TESTNET })
            .addOperation(benjiOp).setTimeout(60).build();
        benjiTx = await server.prepareTransaction(benjiTx);
        benjiTx.sign(aliceKeypair);
        const sentBenji = await server.sendTransaction(benjiTx);
        await waitForTx(server, sentBenji.hash);
    }
    console.log("USDY & BENJI transferred to workers successfully!");

    // Workers approve Issuers in parallel
    console.log("\n--- Workers approving Issuers in parallel ---");
    const approvePromises = workers.map(async (worker, index) => {
        const workerAddr = worker.publicKey();
        
        // Approve Issuer1 and Issuer2 on USDY
        for (const issuer of [CONTRACTS.Issuer1, CONTRACTS.Issuer2]) {
            const acc = await getAccountWithRetry(server, workerAddr);
            const op = usdyContract.call(
                "approve",
                new Address(workerAddr).toScVal(),
                new Address(issuer).toScVal(),
                nativeToScVal(25000000n, { type: "i128" }),
                xdr.ScVal.scvU32(4000000)
            );
            let approveTx = new TransactionBuilder(acc, { fee: "100000", networkPassphrase: Networks.TESTNET })
                .addOperation(op).setTimeout(60).build();
            approveTx = await server.prepareTransaction(approveTx);
            approveTx.sign(worker);
            const sentApp = await server.sendTransaction(approveTx);
            await waitForTx(server, sentApp.hash);
        }

        // Approve Issuer3 and Issuer4 on BENJI
        for (const issuer of [CONTRACTS.Issuer3, CONTRACTS.Issuer4]) {
            const acc = await getAccountWithRetry(server, workerAddr);
            const op = benjiContract.call(
                "approve",
                new Address(workerAddr).toScVal(),
                new Address(issuer).toScVal(),
                nativeToScVal(25000000n, { type: "i128" }),
                xdr.ScVal.scvU32(4000000)
            );
            let approveTx = new TransactionBuilder(acc, { fee: "100000", networkPassphrase: Networks.TESTNET })
                .addOperation(op).setTimeout(60).build();
            approveTx = await server.prepareTransaction(approveTx);
            approveTx.sign(worker);
            const sentApp = await server.sendTransaction(approveTx);
            await waitForTx(server, sentApp.hash);
        }
    });
    await Promise.all(approvePromises);
    console.log("All workers completed approvals successfully!");

    console.log("\n--- Starting Concurrent Fuzz Test (1000 transactions) ---");

    let globalTestId = 1;

    // Launch worker queue in parallel
    const workerPromises = workers.map(async (worker, workerIndex) => {
        const workerAddr = worker.publicKey();
        
        for (let t = 0; t < txPerWorker; t++) {
            const testId = globalTestId++;
            // Randomly choose asset (1-4)
            const assetNum = Math.floor(Math.random() * 4) + 1;
            let issuer = CONTRACTS.Issuer1;
            let assetName = "Asset1_OndoLT";
            if (assetNum === 2) { issuer = CONTRACTS.Issuer2; assetName = "Asset2_OndoPT"; }
            else if (assetNum === 3) { issuer = CONTRACTS.Issuer3; assetName = "Asset3_FranklinDLT"; }
            else if (assetNum === 4) { issuer = CONTRACTS.Issuer4; assetName = "Asset4_FranklinDPT"; }

            // Random deposit value between 1000 and 100000
            const randomVal = BigInt(Math.floor(Math.random() * 99000) + 1000);

            console.log(`[Worker ${workerIndex + 1}] Running Test ${testId}: Deposit ${randomVal} to ${assetName}`);
            
            let success = false;
            let attempts = 0;
            let lastErr = "";
            while (!success && attempts < 5) {
                attempts++;
                try {
                    const acc = await getAccountWithRetry(server, workerAddr);
                    const issuerContract = new Contract(issuer);
                    const op = issuerContract.call(
                        "deposit",
                        new Address(workerAddr).toScVal(),
                        nativeToScVal(randomVal, { type: "u128" }),
                        xdr.ScVal.scvVoid()
                    );
                    let depositTx = new TransactionBuilder(acc, { fee: "100000", networkPassphrase: Networks.TESTNET })
                        .addOperation(op).setTimeout(60).build();
                    depositTx = await server.prepareTransaction(depositTx);
                    depositTx.sign(worker);
                    const sentDep = await server.sendTransaction(depositTx);
                    const res = await waitForTx(server, sentDep.hash);
                    
                    await appendCsv(testId, "CONCURRENT DEPOSIT FUZZ", `DEPOSIT_${assetName}_${randomVal}`, "Passed", res.txHash);
                    console.log(`[Worker ${workerIndex + 1}] Test ${testId} Succeeded on attempt ${attempts}: ${res.txHash}`);
                    success = true;
                } catch (err: any) {
                    lastErr = err.message || JSON.stringify(err);
                    console.warn(`[Worker ${workerIndex + 1}] Test ${testId} attempt ${attempts} failed: ${lastErr}. Retrying...`);
                    // Delay to de-synchronize workers
                    await new Promise(resolve => setTimeout(resolve, 1000 + Math.random() * 2000));
                }
            }
            if (!success) {
                let status = "Unexpected Failure";
                if (lastErr.includes("#408") || lastErr.includes("InsufficientVaultValue")) {
                    lastErr = "InsufficientVaultValue";
                    status = "Expected Failure";
                } else if (lastErr.includes("#413") || lastErr.includes("WithdrawalDurationExceeded")) {
                    lastErr = "WithdrawalDurationExceeded";
                    status = "Expected Failure";
                }
                
                await appendCsv(testId, "CONCURRENT DEPOSIT FUZZ", `DEPOSIT_${assetName}_${randomVal}`, status, lastErr);
                console.log(`[Worker ${workerIndex + 1}] Test ${testId} permanently Failed: ${lastErr}`);
            }
        }
    });

    await Promise.all(workerPromises);

    console.log("\n=============================================");
    console.log("🎉 Concurrent fuzz test execution complete!");
    console.log(`Results saved to: ${CSV_FILE}`);
    console.log("=============================================");
}

main().catch(console.error);
