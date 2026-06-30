import {
    Keypair, Address, TransactionBuilder, Contract, Account,
    nativeToScVal, Networks, rpc, xdr, scValToNative
} from "@stellar/stellar-sdk";
import fs from "fs";
import { execSync } from "child_process";
import { loadConfig } from "../../src/config/config";

const config = loadConfig();

const CONTRACTS = {
    Franklin: "CBLF2GHBIBQZS4AJGPH2A34LBINP23EUHHW4CBYUJWPE7LD4GUG7ELCB",
    Issuer1: "CBY56LQZ3RHIODXWILE5BGZOMPYKQH3LPWDJI4HVWZS4JR4ITWA4JU4Y",
    YieldDistributor1: "CB4JMPI7RHDH6SW6LRR4MRRX2QAN5ZZYAGT5DXRFXNAAYI6PBXTGRH7R",
    UsstToken: "CCKGTDEHLT2VXXYS5N5MEV2CY4O7RV7SA32ST7IR4JITELTRIUZZ6MFU",
    Core: "CDZZYW2B7L6NROIQIPDBBVJURAL3ZSWRB63DQSC5JYBTOGGFY6KHC56Q",
    YldToken: "CDCUSDOREN2RZAVAHYXRCGV4KTXKAOTFZMCMZ33USZHVEFE2UK24GWLA"
};

const CONCURRENCY = 5;
const DEPOSITS_PER_WORKER = 20; // 5 * 20 = 100 deposits total for testing

const RESULTS_CSV = "lifecycle_stress_test.csv";
let BASE_FEE = "100000";

const ERROR_MAP: Record<string, string> = {
    "400": "InvalidUpgrader", "401": "InvalidTreasury", "402": "InvalidAsset",
    "403": "AssetNotFound", "404": "AssetNotActive", "405": "AssetIsActive",
    "406": "MinDepositAmount", "407": "SlippageExceeded", "408": "InsufficientVaultValue",
    "409": "WithdrawExpiredNotAllowed", "410": "WithdrawalDurationNotReached",
    "411": "YldDisabled", "412": "YieldDurationNotReached", "413": "WithdrawalDurationExceeded",
    "414": "ZeroWithdrawalFees", "415": "InvalidContractType", "416": "UncollectedFeesExist",
    "417": "UnauthorizedCaller", "600": "UnauthorizedCaller", "601": "AssetNotFound",
    "602": "AssetNotActive", "603": "UnclaimedRewardsExist", "604": "VaultBalanceLow",
    "605": "YldMetadataNotFound", "606": "YldDisabled", "607": "YldYieldDurationNotReached"
};

function parseError(errMessage: string): string {
    // If it's a known mapped error, return just the clean mapped name so we don't break the CSV
    const match = errMessage.match(/Error\(Contract, #(\d+)\)/);
    if (match && match[1] && ERROR_MAP[match[1]]) {
        return `${ERROR_MAP[match[1]]} (Code: ${match[1]})`;
    }
    // Otherwise, return just the first line of the error to avoid 50-line event log dumps in the CSV
    return errMessage.split('\n')[0].trim();
}

async function fundAccountViaFriendbot(publicKey: string) {
    const res = await fetch(`https://friendbot.stellar.org/?addr=${publicKey}`);
    if (!res.ok) {
        const text = await res.text();
        if (!text.includes("already funded")) throw new Error(`Friendbot failed: ${text}`);
    }
}

async function getAccountWithRetry(server: rpc.Server, publicKey: string) {
    for (let i = 0; i < 5; i++) {
        try { return await server.getAccount(publicKey); }
        catch (e) { await new Promise(r => setTimeout(r, 1000 + Math.random() * 2000)); }
    }
    return await server.getAccount(publicKey);
}

async function waitForTx(server: rpc.Server, hash: string): Promise<any> {
    for (let attempt = 0; attempt < 30; attempt++) {
        await new Promise(resolve => setTimeout(resolve, 2000));
        const response = await server.getTransaction(hash);
        if (response.status === "SUCCESS") return response;
        if (response.status === "FAILED") {
            let xdrStr = "";
            try { xdrStr = JSON.stringify(response.resultXdr); } catch (e) { xdrStr = String(response.resultXdr); }
            throw new Error(`Transaction FAILED on-chain [tx:${hash}]: ${xdrStr}`);
        }
    }
    throw new Error(`Transaction timed out waiting for confirmation. [tx:${hash}]`);
}

async function getTokenBalance(server: rpc.Server, contractId: string, address: string): Promise<bigint> {
    const contract = new Contract(contractId);
    const op = contract.call("balance", new Address(address).toScVal());
    const dummy = Keypair.random();
    const tx = new TransactionBuilder(new Account(dummy.publicKey(), "0"), { fee: BASE_FEE, networkPassphrase: Networks.TESTNET })
        .addOperation(op).setTimeout(60).build();
    const sim = await server.simulateTransaction(tx);
    if (!rpc.Api.isSimulationError(sim)) {
        const retval = (sim as rpc.Api.SimulateTransactionSuccessResponse).result?.retval;
        if (retval) return BigInt(scValToNative(retval));
    }
    throw new Error(`Failed to get balance: ${(sim as any).error || "unknown"}`);
}

async function appendCsv(testId: string, phase: string, action: string, status: string, amount: string, detail: string) {
    const safeDetail = detail.replace(/"/g, '""');
    const line = `"${testId}","${phase}","${action}","${status}","${amount}","${safeDetail}","${new Date().toISOString()}"\n`;
    fs.appendFileSync(RESULTS_CSV, line);
}

async function main() {
    process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0";
    const server = new rpc.Server("https://soroban-testnet.stellar.org");

    // Dynamic fee estimation
    try {
        const feeStats = await server.getFeeStats();
        BASE_FEE = (Number(feeStats.sorobanInclusionFee.max) * 5).toString();
        if (Number(BASE_FEE) < 100000) BASE_FEE = "100000";
        console.log(`Using dynamic BASE_FEE: ${BASE_FEE}`);
    } catch (e) {
        console.log("Failed to fetch fee stats, using default 100000");
    }

    fs.writeFileSync(RESULTS_CSV, "Test ID,Phase,Action,Status,Amount,Detail,Timestamp\n");

    console.log("\n--- Setting up 5 Workers ---");
    let workers: Keypair[] = [];
    if (fs.existsSync("workers.json")) {
        const secrets = JSON.parse(fs.readFileSync("workers.json", "utf8"));
        workers = secrets.map((s: string) => Keypair.fromSecret(s));
        console.log("Loaded existing workers from workers.json");
    } else {
        for (let i = 0; i < CONCURRENCY; i++) workers.push(Keypair.random());
        fs.writeFileSync("workers.json", JSON.stringify(workers.map(w => w.secret()), null, 2));
        console.log("Generated and SAVED 5 new workers to workers.json");
    }

    for (const worker of workers) await fundAccountViaFriendbot(worker.publicKey());
    console.log("All workers funded with XLM!");

    console.log("\n--- Checking and Minting Franklin tokens to Workers & Vault ---");
    // 1. Fund the Vault (Issuer1) with a massive amount of Franklin to cover any crazy yield payouts
    console.log("Ensuring Vault (Issuer1) has enough Franklin liquidity...");
    try {
        execSync(`stellar contract invoke --network testnet --id ${CONTRACTS.Franklin} --source-account alice -- mint --caller GBB3O2TXWCWKJ5PPORXY3BCIL6XIEMDVYJBQWWIWLY4BTHRQKOZDQ3WJ --to ${CONTRACTS.Issuer1} --amount 10000000000000000000`);
        console.log(`✅ Funded Issuer1 Vault`);
    } catch (e: any) { 
        console.error(`❌ Failed to fund Issuer1 Vault: ${e.message}`); 
    }

    // 2. Conditionally fund workers
    for (let i = 0; i < workers.length; i++) {
        const worker = workers[i];
        try {
            const bal = await getTokenBalance(server, CONTRACTS.Franklin, worker.publicKey());
            if (bal < 10000000n) { // Less than 1 Franklin (10^7 stroops)
                console.log(`Minting 10^19 Franklin to worker ${i+1}...`);
                execSync(`stellar contract invoke --network testnet --id ${CONTRACTS.Franklin} --source-account alice -- mint --caller GBB3O2TXWCWKJ5PPORXY3BCIL6XIEMDVYJBQWWIWLY4BTHRQKOZDQ3WJ --to ${worker.publicKey()} --amount 10000000000000000000`);
                console.log(`✅ Funded worker ${i+1}`);
            } else {
                console.log(`⏩ Worker ${i+1} already has sufficient Franklin (${bal.toString()}). Skipping mint.`);
            }
        } catch (e: any) { 
            console.error(`❌ Failed to check/fund worker ${i+1}: ${e.message}`); 
        }
    }

    console.log(`\n--- Phase 0: Sequentially executing ${CONCURRENCY * DEPOSITS_PER_WORKER} Deposits ---`);
    const workerNfts: Record<string, {id: number, amount: bigint, claimed: boolean}[]> = {};
    for (const w of workers) workerNfts[w.publicKey()] = [];
    const franklinContract = new Contract(CONTRACTS.Franklin);

    for (let workerIndex = 0; workerIndex < workers.length; workerIndex++) {
        const worker = workers[workerIndex];
        for (let i = 0; i < DEPOSITS_PER_WORKER; i++) {
            // Fuzzing: Generate a random deposit across varied ranges
            let randomDepositVal: number;
            const rand = Math.random();
            if (rand < 0.1) {
                // 10% chance of a very small amount (1 to 999)
                randomDepositVal = Math.floor(Math.random() * 999) + 1;
            } else if (rand < 0.2) {
                // 10% chance of a very large amount (100,000 to 5,000,000)
                randomDepositVal = Math.floor(Math.random() * 4900000) + 100000;
            } else {
                // 80% chance of a normal amount (10,000 to 99,999)
                randomDepositVal = Math.floor(Math.random() * 90000) + 10000;
            }
            const randomDeposit = BigInt(randomDepositVal);
            try {
                const balBefore = await getTokenBalance(server, CONTRACTS.Franklin, worker.publicKey());
                
                const acc = await getAccountWithRetry(server, worker.publicKey());
                const issuerContract = new Contract(CONTRACTS.Issuer1);
                
                const approveOp = franklinContract.call("approve",
                    new Address(worker.publicKey()).toScVal(),
                    new Address(CONTRACTS.Issuer1).toScVal(),
                    nativeToScVal(10000000000000000000n, {type: "i128"}),
                    xdr.ScVal.scvU32(4000000)
                );
                
                let approveTx = new TransactionBuilder(acc, { fee: BASE_FEE, networkPassphrase: Networks.TESTNET })
                    .addOperation(approveOp).setTimeout(60).build();
                approveTx = await server.prepareTransaction(approveTx);
                approveTx.sign(worker);
                const sentApprove = await server.sendTransaction(approveTx);
                await waitForTx(server, sentApprove.hash);

                let depositSuccess = false;
                let attempts = 0;
                while (!depositSuccess && attempts < 5) {
                    attempts++;
                    try {
                        const accDep = await getAccountWithRetry(server, worker.publicKey());
                        const depositOp = issuerContract.call("deposit",
                            new Address(worker.publicKey()).toScVal(),
                            nativeToScVal(randomDeposit, {type: "u128"}),
                            xdr.ScVal.scvVoid()
                        );

                        let depositTx = new TransactionBuilder(accDep, { fee: BASE_FEE, networkPassphrase: Networks.TESTNET })
                            .addOperation(depositOp).setTimeout(60).build();
                        depositTx = await server.prepareTransaction(depositTx);
                        depositTx.sign(worker);
                        const sentDep = await server.sendTransaction(depositTx);
                        const res = await waitForTx(server, sentDep.hash);
                        
                        const returnValue = (res as any).returnValue;
                        const yldTokenId = Number(scValToNative(returnValue));
                        
                        // Assertion
                        const balAfter = await getTokenBalance(server, CONTRACTS.Franklin, worker.publicKey());
                        if (balBefore - balAfter !== randomDeposit) {
                            throw new Error(`Assertion failed: Franklin balance changed by ${balBefore - balAfter}, expected ${randomDeposit}`);
                        }

                        workerNfts[worker.publicKey()].push({id: yldTokenId, amount: randomDeposit, claimed: false});
                        console.log(`[Worker ${workerIndex+1}] Deposit ${i+1} SUCCESS! Mapped NFT: ${yldTokenId} (Tx: ${res.txHash})`);
                        await appendCsv(`DEP-${workerIndex}-${i}`, "PHASE_0_DEPOSIT", "Deposit", "Passed", randomDeposit.toString(), res.txHash);
                        depositSuccess = true;
                    } catch (e: any) {
                        const parsedErr = parseError(e.message || JSON.stringify(e));
                        if (attempts === 5) {
                            console.log(`[Worker ${workerIndex+1}] Deposit ${i+1} FAILED after 5 attempts: ${parsedErr}`);
                            await appendCsv(`DEP-${workerIndex}-${i}`, "PHASE_0_DEPOSIT", "Deposit", "Failed", randomDeposit.toString(), parsedErr);
                        } else {
                            await new Promise(r => setTimeout(r, 1000 + Math.random() * 2000));
                        }
                    }
                }
            } catch (e: any) {
                const parsedErr = parseError(e.message);
                console.log(`[Worker ${workerIndex+1}] Deposit ${i+1} FAILED: ${parsedErr}`);
                await appendCsv(`DEP-${workerIndex}-${i}`, "PHASE_0_DEPOSIT", "Deposit", "Failed", randomDeposit.toString(), parsedErr);
            }
        }
    }

    console.log("\n--- Phase A: Alice Distributes Yield via CLI ---");
    try {
        execSync(`stellar contract invoke --network testnet --id ${CONTRACTS.Issuer1} --source-account alice -- distribute_yield --caller GBB3O2TXWCWKJ5PPORXY3BCIL6XIEMDVYJBQWWIWLY4BTHRQKOZDQ3WJ`);
        console.log(`✅ Yield Distributed Successfully by Alice!`);
        await appendCsv(`YIELD`, "PHASE_A_DISTRIBUTE", "Yield", "Passed", "N/A", "CLI Success");
    } catch (e: any) {
        console.log(`❌ Yield Distribution FAILED: ${e.message}`);
        await appendCsv(`YIELD`, "PHASE_A_DISTRIBUTE", "Yield", "Failed", "N/A", e.message);
    }

    console.log("\n--- Phase B: Concurrently Claiming Yield ---");
    const claimPromises = workers.map(async (worker, workerIndex) => {
        const nfts = workerNfts[worker.publicKey()];
        for (const nft of nfts) {
            // Fuzzing: Randomly skip claiming yield
            if (Math.random() < 0.5) {
                console.log(`[Worker ${workerIndex+1}] Randomly SKIPPED claiming yield for NFT ${nft.id}`);
                await appendCsv(`CLAIM-${nft.id}`, "PHASE_B_CLAIM", "Claim", "Skipped", "N/A", "Fuzzing: Skipped claim intentionally");
                continue;
            }

            let claimSuccess = false;
            let attempts = 0;
            while (!claimSuccess && attempts < 3) {
                attempts++;
                try {
                    const franklinBalBefore = await getTokenBalance(server, CONTRACTS.Franklin, worker.publicKey());

                    const acc = await getAccountWithRetry(server, worker.publicKey());
                    const distContract = new Contract(CONTRACTS.YieldDistributor1);
                    const op = distContract.call("claim", 
                        new Address(worker.publicKey()).toScVal(),
                        nativeToScVal(nft.id, { type: "u64" })
                    );
                    let tx = new TransactionBuilder(acc, { fee: BASE_FEE, networkPassphrase: Networks.TESTNET })
                        .addOperation(op).setTimeout(60).build();
                    tx = await server.prepareTransaction(tx);
                    tx.sign(worker);
                    const sent = await server.sendTransaction(tx);
                    const res = await waitForTx(server, sent.hash);

                    // Assertion
                    const franklinBalAfter = await getTokenBalance(server, CONTRACTS.Franklin, worker.publicKey());
                    const yieldReceived = franklinBalAfter - franklinBalBefore;
                    if (yieldReceived <= 0n) {
                        throw new Error(`Assertion failed: Franklin balance did not increase after claim`);
                    }

                    nft.claimed = true;
                    console.log(`[Worker ${workerIndex+1}] Claimed NFT ${nft.id} SUCCESS (Yield: ${yieldReceived}): ${res.txHash}`);
                    await appendCsv(`CLAIM-${nft.id}`, "PHASE_B_CLAIM", "Claim", "Passed", yieldReceived.toString(), res.txHash);
                    claimSuccess = true;
                } catch (e: any) {
                    const parsedErr = parseError(e.message || "");
                    if (attempts === 3) {
                        console.log(`[Worker ${workerIndex+1}] Claim NFT ${nft.id} FAILED after 3 attempts: ${parsedErr}`);
                        await appendCsv(`CLAIM-${nft.id}`, "PHASE_B_CLAIM", "Claim", "Failed", "N/A", parsedErr);
                    } else {
                        await new Promise(r => setTimeout(r, 1000 + Math.random() * 2000));
                    }
                }
            }
        }
    });
    await Promise.all(claimPromises);

    console.log("\n--- Phase C: Concurrently Withdrawing NFTs ---");
    const withdrawPromises = workers.map(async (worker, workerIndex) => {
        const nfts = workerNfts[worker.publicKey()];
        for (const nft of nfts) {
            let withdrawSuccess = false;
            let attempts = 0;
            while (!withdrawSuccess && attempts < 3) {
                attempts++;
                try {
                    const franklinBalBefore = await getTokenBalance(server, CONTRACTS.Franklin, worker.publicKey());

                    const acc = await getAccountWithRetry(server, worker.publicKey());
                    const issuerContract = new Contract(CONTRACTS.Issuer1);
                    const usstContract = new Contract(CONTRACTS.UsstToken);
                    
                    const latestLedger = await server.getLatestLedger();
                    const liveUntilLedger = latestLedger.sequence + 10000;
                    
                    const approveOp = usstContract.call("approve",
                        new Address(worker.publicKey()).toScVal(),
                        new Address(CONTRACTS.Core).toScVal(),
                        nativeToScVal(1000000000000000000n, {type: "i128"}),
                        nativeToScVal(liveUntilLedger, {type: "u32"})
                    );
                    let approveTx = new TransactionBuilder(acc, { fee: BASE_FEE, networkPassphrase: Networks.TESTNET })
                        .addOperation(approveOp).setTimeout(60).build();
                    approveTx = await server.prepareTransaction(approveTx);
                    approveTx.sign(worker);
                    const sentApprove = await server.sendTransaction(approveTx);
                    await waitForTx(server, sentApprove.hash);

                    const acc2 = await getAccountWithRetry(server, worker.publicKey());
                    const yldContract = new Contract(CONTRACTS.YldToken);
                    const approveYldOp = yldContract.call("approve_for_all",
                        new Address(worker.publicKey()).toScVal(),
                        new Address(CONTRACTS.Core).toScVal(),
                        nativeToScVal(liveUntilLedger, {type: "u32"})
                    );
                    let approveYldTx = new TransactionBuilder(acc2, { fee: BASE_FEE, networkPassphrase: Networks.TESTNET })
                        .addOperation(approveYldOp).setTimeout(60).build();
                    approveYldTx = await server.prepareTransaction(approveYldTx);
                    approveYldTx.sign(worker);
                    const sentApproveYld = await server.sendTransaction(approveYldTx);
                    await waitForTx(server, sentApproveYld.hash);

                    const acc3 = await getAccountWithRetry(server, worker.publicKey());
                    const op = issuerContract.call("withdraw", 
                        new Address(worker.publicKey()).toScVal(),
                        nativeToScVal(nft.id, { type: "u32" }),
                        xdr.ScVal.scvVoid()
                    );
                    let tx = new TransactionBuilder(acc3, { fee: BASE_FEE, networkPassphrase: Networks.TESTNET })
                        .addOperation(op).setTimeout(60).build();
                    tx = await server.prepareTransaction(tx);
                    tx.sign(worker);
                    const sent = await server.sendTransaction(tx);
                    const res = await waitForTx(server, sent.hash);
                    
                    // Assertion
                    const franklinBalAfter = await getTokenBalance(server, CONTRACTS.Franklin, worker.publicKey());
                    const withdrawnAmount = franklinBalAfter - franklinBalBefore;
                    // Note: If withdrawal fee applies, it might not exactly match deposit. 
                    // But we ensure it increased.
                    if (withdrawnAmount <= 0n) {
                        throw new Error(`Assertion failed: Franklin balance did not increase on withdraw`);
                    }

                    console.log(`[Worker ${workerIndex+1}] Withdrew NFT ${nft.id} SUCCESS (Returned: ${withdrawnAmount}): ${res.txHash}`);
                    await appendCsv(`WTHD-${nft.id}`, "PHASE_C_WITHDRAW", "Withdraw", "Passed", withdrawnAmount.toString(), res.txHash);
                    withdrawSuccess = true;
                } catch (e: any) {
                    const parsedErr = parseError(e.message || "");
                    if (parsedErr.includes("WithdrawalDurationNotReached") || 
                        parsedErr.includes("YieldDurationNotReached") ||
                        parsedErr.includes("UnclaimedRewardsExist")) {
                        console.log(`[Worker ${workerIndex+1}] Withdraw NFT ${nft.id} correctly blocked: ${parsedErr}`);
                        await appendCsv(`WTHD-${nft.id}`, "PHASE_C_WITHDRAW", "Withdraw", "Expected Failure", "N/A", parsedErr);
                        withdrawSuccess = true; 
                    } else if (attempts === 3) {
                        console.log(`[Worker ${workerIndex+1}] Withdraw NFT ${nft.id} FAILED after 3 attempts: ${parsedErr}`);
                        await appendCsv(`WTHD-${nft.id}`, "PHASE_C_WITHDRAW", "Withdraw", "Unexpected Failure", "N/A", parsedErr);
                    } else {
                        await new Promise(r => setTimeout(r, 1000 + Math.random() * 2000));
                    }
                }
            }
        }
    });
    await Promise.all(withdrawPromises);

    console.log("\n=============================================");
    console.log(`🎉 ${CONCURRENCY * DEPOSITS_PER_WORKER} Deposit Test Run Complete!`);
    console.log(`Results saved to: ${RESULTS_CSV}`);
    console.log("=============================================");
}

main().catch(console.error);
