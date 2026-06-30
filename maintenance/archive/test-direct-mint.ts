/**
 * test-direct-mint.ts
 * 
 * Tries calling `mint` directly on the UsstToken contract.
 * Standard Soroban tokens have: mint(to: Address, amount: i128)
 * Only the token admin can call this.
 */

import {
    Keypair, Address, TransactionBuilder, Contract,
    nativeToScVal, Networks, scValToNative
} from "@stellar/stellar-sdk";
import { rpc } from "@stellar/stellar-sdk";
import { loadConfig } from "./src/config";

async function main() {
    process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0";
    const config = loadConfig();
    const server = new rpc.Server(config.rpcUrl);
    if (!config.sourceSecret) throw new Error("SOURCE_SECRET required in .env");
    const keypair = Keypair.fromSecret(config.sourceSecret);
    const aliceAddress = keypair.publicKey();
    const networkPassphrase = config.network === "testnet" ? Networks.TESTNET : Networks.PUBLIC;

    const usstToken = "CBBEVVUUT3FXRN434AE23KLDLBPZFD75US5GHH6GFD6X6WAOEFOU5PCD";
    const recipient = Keypair.random().publicKey();

    console.log(`Alice: ${aliceAddress}`);
    console.log(`UsstToken: ${usstToken}`);
    console.log(`Mint to: ${recipient}`);
    console.log(`Amount: 100 (i128)\n`);

    // Step 1: Check who the admin is
    console.log("--- Checking token admin ---");
    try {
        const account = await server.getAccount(aliceAddress);
        const contract = new Contract(usstToken);
        
        // Try to read the admin
        const adminOp = contract.call("admin");
        let adminTx = new TransactionBuilder(account, { fee: "100000", networkPassphrase })
            .addOperation(adminOp)
            .setTimeout(60)
            .build();
        const adminSim = await server.simulateTransaction(adminTx);
        if (!rpc.Api.isSimulationError(adminSim)) {
            const adminVal = (adminSim as rpc.Api.SimulateTransactionSuccessResponse).result?.retval;
            if (adminVal) {
                const admin = scValToNative(adminVal);
                console.log(`Token admin: ${admin}`);
                console.log(`Alice is admin: ${admin === aliceAddress}`);
            }
        } else {
            console.log("Could not query admin (function may not exist)");
        }
    } catch (err: any) {
        console.log(`Admin check failed: ${err.message}`);
    }

    // Step 2: Try minting with different signatures
    console.log("\n--- Attempting mint on UsstToken ---");
    
    // Signature variants to try:
    const mintVariants = [
        { name: "mint(admin, to, amount)", args: [
            new Address(aliceAddress).toScVal(),
            new Address(recipient).toScVal(),
            nativeToScVal(100n, { type: "i128" })
        ]},
        { name: "mint(to, amount)", args: [
            new Address(recipient).toScVal(),
            nativeToScVal(100n, { type: "i128" })
        ]},
        { name: "mint(admin, to, amount) with 1 unit", args: [
            new Address(aliceAddress).toScVal(),
            new Address(recipient).toScVal(),
            nativeToScVal(1n, { type: "i128" })
        ]},
    ];

    for (const variant of mintVariants) {
        console.log(`\nTrying: ${variant.name}`);
        try {
            const account = await server.getAccount(aliceAddress);
            const contract = new Contract(usstToken);
            const op = contract.call("mint", ...variant.args);

            let tx = new TransactionBuilder(account, { fee: "100000", networkPassphrase })
                .addOperation(op)
                .setTimeout(60)
                .build();

            const simResult = await server.simulateTransaction(tx);
            
            if (rpc.Api.isSimulationError(simResult)) {
                const errMsg = (simResult as any).error || "unknown";
                // Extract the key error
                if (errMsg.includes("MismatchingParameterLen")) {
                    console.log(`  Wrong param count, skipping...`);
                    continue;
                }
                console.log(`  Simulation failed: ${errMsg.substring(0, 200)}`);
                continue;
            }

            console.log("  ✅ Simulation succeeded! Submitting...");
            tx = await server.prepareTransaction(tx);
            tx.sign(keypair);

            const sent = await server.sendTransaction(tx);
            console.log(`  Submit status: ${sent.status}, hash: ${sent.hash}`);

            if (sent.status !== "PENDING" && sent.status !== "DUPLICATE") {
                console.log(`  Rejected: ${JSON.stringify(sent)}`);
                continue;
            }

            for (let i = 0; i < 30; i++) {
                await new Promise(r => setTimeout(r, 2000));
                const resp = await server.getTransaction(sent.hash);
                if (resp.status === "SUCCESS") {
                    console.log(`\n🎉 Mint confirmed in ledger ${resp.ledger}!`);
                    console.log(`A "mint" event was emitted on ${usstToken}`);
                    console.log(`\nNow run: npx ts-node run-debug-indexer.ts`);
                    console.log(`Then check: http://localhost:8080/v1/holders`);
                    return;
                }
                if (resp.status === "FAILED") {
                    console.log(`  On-chain failure: ${resp.resultXdr}`);
                    break;
                }
            }
        } catch (err: any) {
            console.log(`  Error: ${err.message?.substring(0, 200)}`);
        }
    }

    console.log(`\n❌ All mint variants failed.`);
    console.log(`Alice (${aliceAddress}) is likely NOT the admin of this token.`);
    console.log(`The deployer/admin is probably: GAQ44YTNFVMG2N3LFIUJA2AKQTXGSJBC3XNCMARQGHDFHD2TYZW6FIN3`);
    console.log(`You need the secret key for that account to mint tokens.`);
}

main().catch(err => { console.error(err); process.exitCode = 1; });
