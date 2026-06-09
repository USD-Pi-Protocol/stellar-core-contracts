/**
 * test-mint-tx.ts
 * 
 * This script:
 * 1. Checks Alice's (SOURCE_SECRET) USST balance first
 * 2. Attempts a small transfer of the native XLM SAC (Stellar Asset Contract) 
 *    which is always available, to generate a "transfer" event that our indexer watches
 * 3. If that doesn't work, tries minting USST via the Issuer contract
 * 
 * Usage: npx ts-node test-mint-tx.ts
 */

import {
    Keypair, Address, TransactionBuilder, Operation, nativeToScVal,
    Networks, scValToNative, Contract, xdr
} from "@stellar/stellar-sdk";
import { rpc } from "@stellar/stellar-sdk";
import { loadConfig } from "./src/config";

async function main() {
    process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0";
    const config = loadConfig();
    if (!config.sourceSecret) throw new Error("SOURCE_SECRET is required in .env");

    const server = new rpc.Server(config.rpcUrl);
    const keypair = Keypair.fromSecret(config.sourceSecret);
    const aliceAddress = keypair.publicKey();
    const networkPassphrase = config.network === "testnet" ? Networks.TESTNET : Networks.PUBLIC;

    console.log(`=== Test Transaction Script ===`);
    console.log(`Alice (sender): ${aliceAddress}`);
    console.log(`Network: ${config.network}`);
    console.log(`RPC: ${config.rpcUrl}\n`);

    // The UsstToken contract from the stbl-testnet deployment tag 
    const usstTokenAddress = "CBBEVVUUT3FXRN434AE23KLDLBPZFD75US5GHH6GFD6X6WAOEFOU5PCD";

    // Step 1: Check Alice's USST balance
    console.log(`--- Step 1: Checking Alice's USST balance ---`);
    try {
        const balanceResult = await callContractView(server, usstTokenAddress, "balance", [
            new Address(aliceAddress).toScVal()
        ], aliceAddress, networkPassphrase);
        const balance = scValToNative(balanceResult);
        console.log(`Alice's USST balance: ${balance}`);

        if (BigInt(balance) > 0n) {
            console.log(`\n--- Step 2: Alice HAS balance. Attempting transfer ---`);
            const recipient = Keypair.random().publicKey();
            console.log(`Recipient: ${recipient}`);
            await doTransfer(server, keypair, usstTokenAddress, aliceAddress, recipient, 1n, networkPassphrase);
            return;
        } else {
            console.log(`Alice has 0 USST balance. Cannot transfer.`);
        }
    } catch (err: any) {
        console.log(`Could not check balance: ${err.message}`);
    }

    // Step 2: Try minting via the Issuer contract
    console.log(`\n--- Step 2: Attempting mint via Issuer-1-Contract ---`);
    // From deployments.json stbl-testnet tag
    const issuerAddress = "CDL5YIKNICWRW4K7W3GNMQPB7VWNUVF2DZWI4G6NBGEA5RAVNDPAQ55G";
    try {
        const recipient = Keypair.random().publicKey();
        console.log(`Mint recipient: ${recipient}`);
        await doMint(server, keypair, issuerAddress, usstTokenAddress, recipient, 100n, networkPassphrase);
        return;
    } catch (err: any) {
        console.log(`Issuer mint failed: ${err.message}`);
    }

    // Step 3: Fallback — try a direct native XLM payment (classic Stellar op)
    // This won't trigger a Soroban contract event, but let's at least confirm the account works
    console.log(`\n--- Step 3: Fallback — Native XLM payment to verify account works ---`);
    try {
        const recipient = Keypair.random().publicKey();
        console.log(`XLM Recipient: ${recipient}`);
        
        const account = await server.getAccount(aliceAddress);
        const tx = new TransactionBuilder(account, { fee: "100000", networkPassphrase })
            .addOperation(Operation.createAccount({
                destination: recipient,
                startingBalance: "10"
            }))
            .setTimeout(60)
            .build();
        tx.sign(keypair);

        console.log("Submitting native XLM transaction...");
        const sent = await server.sendTransaction(tx);
        console.log(`Submit status: ${sent.status}, hash: ${sent.hash}`);

        if (sent.status === "PENDING" || sent.status === "DUPLICATE") {
            const result = await waitForTx(server, sent.hash);
            if (result) {
                console.log(`\n✅ Native XLM tx confirmed in ledger ${result.ledger}`);
                console.log(`Note: This is a classic Stellar tx, NOT a Soroban contract event.`);
                console.log(`The indexer only picks up Soroban contract events, not classic payments.`);
            }
        } else {
            console.log(`Transaction rejected: ${JSON.stringify(sent)}`);
        }
    } catch (err: any) {
        console.error(`Native XLM payment also failed: ${err.message}`);
    }

    console.log(`\n=== Summary ===`);
    console.log(`If all contract calls failed with Error #100, it means:`);
    console.log(`- The SOURCE_SECRET account may not have the required role (e.g., MINTER) on these contracts`);
    console.log(`- The contract may require specific authorization setup`);
    console.log(`- You may need to use the actual admin/deployer account that has permissions`);
}

async function doTransfer(
    server: rpc.Server, keypair: Keypair, contractId: string,
    from: string, to: string, amount: bigint, networkPassphrase: string
) {
    const account = await server.getAccount(from);
    const contract = new Contract(contractId);

    const op = contract.call(
        "transfer",
        new Address(from).toScVal(),
        new Address(to).toScVal(),
        nativeToScVal(amount, { type: "i128" })
    );

    let tx = new TransactionBuilder(account, { fee: "100000", networkPassphrase })
        .addOperation(op)
        .setTimeout(60)
        .build();

    console.log("Preparing transfer transaction...");
    tx = await server.prepareTransaction(tx);
    tx.sign(keypair);

    console.log("Submitting transfer...");
    const sent = await server.sendTransaction(tx);
    console.log(`Submit status: ${sent.status}, hash: ${sent.hash}`);

    if (sent.status !== "PENDING" && sent.status !== "DUPLICATE") {
        throw new Error(`Transaction rejected: ${JSON.stringify(sent)}`);
    }

    const result = await waitForTx(server, sent.hash);
    if (result) {
        console.log(`\n✅ Transfer confirmed in ledger ${result.ledger}!`);
        console.log(`A "transfer" event should have been emitted.`);
        console.log(`Run 'npx ts-node run-debug-indexer.ts' to pick it up.`);
    }
}

async function doMint(
    server: rpc.Server, keypair: Keypair, issuerContractId: string,
    tokenContractId: string, to: string, amount: bigint, networkPassphrase: string
) {
    const account = await server.getAccount(keypair.publicKey());
    const contract = new Contract(issuerContractId);

    // Try calling "mint" on the issuer contract
    const op = contract.call(
        "mint",
        new Address(to).toScVal(),
        nativeToScVal(amount, { type: "i128" })
    );

    let tx = new TransactionBuilder(account, { fee: "100000", networkPassphrase })
        .addOperation(op)
        .setTimeout(60)
        .build();

    console.log("Preparing mint transaction...");
    tx = await server.prepareTransaction(tx);
    tx.sign(keypair);

    console.log("Submitting mint...");
    const sent = await server.sendTransaction(tx);
    console.log(`Submit status: ${sent.status}, hash: ${sent.hash}`);

    if (sent.status !== "PENDING" && sent.status !== "DUPLICATE") {
        throw new Error(`Transaction rejected: ${JSON.stringify(sent)}`);
    }

    const result = await waitForTx(server, sent.hash);
    if (result) {
        console.log(`\n✅ Mint confirmed in ledger ${result.ledger}!`);
        console.log(`A "mint" event should have been emitted on the token contract.`);
        console.log(`Run 'npx ts-node run-debug-indexer.ts' to pick it up.`);
    }
}

async function callContractView(
    server: rpc.Server, contractId: string, fnName: string,
    args: xdr.ScVal[], sourceAccount: string, networkPassphrase: string
): Promise<xdr.ScVal> {
    const account = await server.getAccount(sourceAccount);
    const contract = new Contract(contractId);
    const op = contract.call(fnName, ...args);
    let tx = new TransactionBuilder(account, { fee: "100000", networkPassphrase })
        .addOperation(op)
        .setTimeout(60)
        .build();
    const simResult = await server.simulateTransaction(tx);
    if (rpc.Api.isSimulationError(simResult)) {
        throw new Error(`Simulation failed: ${(simResult as any).error}`);
    }
    return (simResult as rpc.Api.SimulateTransactionSuccessResponse).result!.retval;
}

async function waitForTx(server: rpc.Server, hash: string) {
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

main().catch(err => {
    console.error("\n❌ Fatal error:", err.message || err);
    process.exitCode = 1;
});
