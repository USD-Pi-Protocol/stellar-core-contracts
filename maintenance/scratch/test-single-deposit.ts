import {
    Keypair, Address, TransactionBuilder, Contract,
    nativeToScVal, Networks, scValToNative, xdr, rpc
} from "@stellar/stellar-sdk";
import { loadConfig } from "../src/config";
import https from "https";

const ALICE_SECRET = "SCTV3GL5KVKO7AOYDW42X3YTA36DVVL3VRSTUDSLTSHPO2KUHFNFFZGT";
const CONTRACTS = {
    Usdy: "CBAX3ONV37WHSEUM4TOM3CZOPHNYDZXYSOQNCMK2DJB4YG2WQFFBEFIV",
    Benji: "CCWNM3F6256F6QMBGD5DQVKCI2DSA2PSNKGUWJPJ73GJX2FRMWGYIRHU",
    Issuer1: "CDL5YIKNICWRW4K7W3GNMQPB7VWNUVF2DZWI4G6NBGEA5RAVNDPAQ55G",
    Issuer2: "CAZZZLEEDC7VQFCMQOVG4OJV62WYKK2ACR2RNBE2T4KFYGHTCPT3RAY4",
    Issuer3: "CBM4SAH5XIRURCMYCKRIOANIYV2547OT323XGMOFTRHLBEQENFM27VHC",
    Issuer4: "CCLE5DBAXDB7T4VXACUWMM4HCM2ZWVBL55D7VM5STQCRA4B3CZEXCRXM",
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

function fund(address: string): Promise<void> {
    return new Promise((resolve, reject) => {
        https.get(`https://friendbot.stellar.org/?addr=${address}`, (res) => {
            if (res.statusCode && res.statusCode >= 200 && res.statusCode < 300) resolve();
            else reject(new Error(`Friendbot failed: ${res.statusCode}`));
        }).on("error", reject);
    });
}

async function main() {
    process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0";
    const config = loadConfig();
    const server = new rpc.Server(config.rpcUrl);
    
    const aliceKeypair = Keypair.fromSecret(ALICE_SECRET);
    const worker = Keypair.random();
    
    console.log(`Worker: ${worker.publicKey()}`);
    await fund(worker.publicKey());
    console.log("Worker funded with XLM.");
    
    const usdyContract = new Contract(CONTRACTS.Usdy);
    const benjiContract = new Contract(CONTRACTS.Benji);
    
    // Transfer USDY
    let aliceAcc = await server.getAccount(aliceKeypair.publicKey());
    let txUsdy = await server.prepareTransaction(
        new TransactionBuilder(aliceAcc, { fee: "100000", networkPassphrase: Networks.TESTNET })
            .addOperation(usdyContract.call("transfer", new Address(aliceKeypair.publicKey()).toScVal(), new Address(worker.publicKey()).toScVal(), nativeToScVal(200000000n, { type: "i128" })))
            .setTimeout(60).build()
    );
    txUsdy.sign(aliceKeypair);
    const s1 = await server.sendTransaction(txUsdy);
    await waitForTx(server, s1.hash);
    console.log("USDY transferred to worker.");

    // Transfer BENJI
    aliceAcc = await server.getAccount(aliceKeypair.publicKey());
    let txBenji = await server.prepareTransaction(
        new TransactionBuilder(aliceAcc, { fee: "100000", networkPassphrase: Networks.TESTNET })
            .addOperation(benjiContract.call("transfer", new Address(aliceKeypair.publicKey()).toScVal(), new Address(worker.publicKey()).toScVal(), nativeToScVal(200000000n, { type: "i128" })))
            .setTimeout(60).build()
    );
    txBenji.sign(aliceKeypair);
    const sBenji = await server.sendTransaction(txBenji);
    await waitForTx(server, sBenji.hash);
    console.log("BENJI transferred to worker.");
    
    // Approve Issuer 1
    let workerAcc = await server.getAccount(worker.publicKey());
    let txApp1 = await server.prepareTransaction(
        new TransactionBuilder(workerAcc, { fee: "100000", networkPassphrase: Networks.TESTNET })
            .addOperation(usdyContract.call("approve", new Address(worker.publicKey()).toScVal(), new Address(CONTRACTS.Issuer1).toScVal(), nativeToScVal(200000000n, { type: "i128" }), xdr.ScVal.scvU32(4000000)))
            .setTimeout(60).build()
    );
    txApp1.sign(worker);
    const sApp1 = await server.sendTransaction(txApp1);
    await waitForTx(server, sApp1.hash);

    // Approve Issuer 2
    workerAcc = await server.getAccount(worker.publicKey());
    let txApp2 = await server.prepareTransaction(
        new TransactionBuilder(workerAcc, { fee: "100000", networkPassphrase: Networks.TESTNET })
            .addOperation(usdyContract.call("approve", new Address(worker.publicKey()).toScVal(), new Address(CONTRACTS.Issuer2).toScVal(), nativeToScVal(200000000n, { type: "i128" }), xdr.ScVal.scvU32(4000000)))
            .setTimeout(60).build()
    );
    txApp2.sign(worker);
    const sApp2 = await server.sendTransaction(txApp2);
    await waitForTx(server, sApp2.hash);

    // Approve Issuer 3
    workerAcc = await server.getAccount(worker.publicKey());
    let txApp3 = await server.prepareTransaction(
        new TransactionBuilder(workerAcc, { fee: "100000", networkPassphrase: Networks.TESTNET })
            .addOperation(benjiContract.call("approve", new Address(worker.publicKey()).toScVal(), new Address(CONTRACTS.Issuer3).toScVal(), nativeToScVal(200000000n, { type: "i128" }), xdr.ScVal.scvU32(4000000)))
            .setTimeout(60).build()
    );
    txApp3.sign(worker);
    const sApp3 = await server.sendTransaction(txApp3);
    await waitForTx(server, sApp3.hash);

    // Approve Issuer 4
    workerAcc = await server.getAccount(worker.publicKey());
    let txApp4 = await server.prepareTransaction(
        new TransactionBuilder(workerAcc, { fee: "100000", networkPassphrase: Networks.TESTNET })
            .addOperation(benjiContract.call("approve", new Address(worker.publicKey()).toScVal(), new Address(CONTRACTS.Issuer4).toScVal(), nativeToScVal(200000000n, { type: "i128" }), xdr.ScVal.scvU32(4000000)))
            .setTimeout(60).build()
    );
    txApp4.sign(worker);
    const sApp4 = await server.sendTransaction(txApp4);
    await waitForTx(server, sApp4.hash);
    console.log("All issuers approved.");
    
    // Test deposits
    const tests = [
        { name: "Asset1_OndoLT", issuer: CONTRACTS.Issuer1 },
        { name: "Asset2_OndoPT", issuer: CONTRACTS.Issuer2 },
        { name: "Asset3_FranklinDLT", issuer: CONTRACTS.Issuer3 },
        { name: "Asset4_FranklinDPT", issuer: CONTRACTS.Issuer4 },
    ];
    
    for (const test of tests) {
        console.log(`\nTesting deposit on ${test.name}...`);
        const workerAccL = await server.getAccount(worker.publicKey());
        const issuerContract = new Contract(test.issuer);
        try {
            let tx3 = new TransactionBuilder(workerAccL, { fee: "100000", networkPassphrase: Networks.TESTNET })
                .addOperation(issuerContract.call("deposit", new Address(worker.publicKey()).toScVal(), nativeToScVal(10000n, { type: "u128" }), xdr.ScVal.scvVoid()))
                .setTimeout(60).build();
            
            tx3 = await server.prepareTransaction(tx3);
            tx3.sign(worker);
            const s3 = await server.sendTransaction(tx3);
            console.log(`Sent tx for ${test.name}. Hash: ${s3.hash}`);
            
            let done = false;
            for (let i = 0; i < 20; i++) {
                await new Promise(r => setTimeout(r, 1000));
                const status = await server.getTransaction(s3.hash);
                if (status.status === "SUCCESS") {
                    console.log(`✅ Success for ${test.name}!`);
                    done = true;
                    break;
                } else if (status.status === "FAILED") {
                    console.log(`❌ On-chain failure for ${test.name}!`);
                    const failRes = status as any;
                    if (failRes.resultXdr) {
                        const base64 = failRes.resultXdr.toXDR("base64");
                        console.log(`  resultXdr base64: ${base64}`);
                        try {
                            const decoded = xdr.TransactionResult.fromXDR(failRes.resultXdr.toXDR(), "raw");
                            console.log(`  Decoded result XDR:`, JSON.stringify(decoded, null, 2));
                        } catch (e) {}
                    }
                    if (failRes.diagnosticEventsXdr) {
                        for (const ev of failRes.diagnosticEventsXdr) {
                            try {
                                const decoded = xdr.DiagnosticEvent.fromXDR(ev, "base64");
                                console.log(`  Diagnostic Event:`, JSON.stringify(decoded.event()));
                            } catch (e) {}
                        }
                    }
                    done = true;
                    break;
                }
            }
            if (!done) {
                console.log(`⚠️ Timeout waiting for ${test.name}`);
            }
        } catch (err: any) {
            console.log(`❌ Error preparing/sending for ${test.name}:`, err.message || err);
            if (err.simulationResponse) {
                console.log("  Simulation Error details:", JSON.stringify(err.simulationResponse, null, 2));
            }
        }
    }
}
main().catch(console.error);
