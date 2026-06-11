import {
    Keypair,
    TransactionBuilder,
    Networks,
    Operation,
    Asset,
    BASE_FEE,
    Account,
    rpc,
    xdr,
    nativeToScVal,
} from "@stellar/stellar-sdk";
import dotenv from "dotenv";
// ============================================================================
// Multi-Signature Helper Class
// ============================================================================

export class MultiSigSigner {
    private server: rpc.Server;
    private networkPassphrase: string;

    constructor(rpcUrl: string, network: "testnet" | "mainnet" | "futurenet") {
        this.server = new rpc.Server(rpcUrl);

        const networks = {
            testnet: Networks.TESTNET,
            futurenet: Networks.FUTURENET,
            mainnet: Networks.PUBLIC,
        };

        this.networkPassphrase = networks[network];
    }

    /**
     * Sign a transaction with multiple signers
     */
    async signWithMultipleSigner(transaction: any, signers: Keypair[]): Promise<any> {
        // Clone transaction to avoid mutation
        let signedTx = transaction;

        // Sign with each signer sequentially
        console.log("🔐 Sign with each signer sequentially...");
        for (const signer of signers) {
            console.log(`🔐 Signing with ${signer.publicKey()}...`);
            signedTx.sign(signer);
            console.log("  ✅ Signer signed");
        }
        return signedTx;
    }

    /**
     * Create and sign a payment transaction with Alice and Bob
     */
    async createTransaction(
        treasuryAddress: string,
        contractAddress: string,
        functionName: string,
        args: xdr.ScVal[]
    ): Promise<any> {
        console.log("💰 Creating multi-sig transaction...");

        // Get treasury account details
        const treasuryAccount = await this.server.getAccount(treasuryAddress);

        const contract = new (require("@stellar/stellar-sdk").Contract)(contractAddress);
        const operation = contract.call(functionName, ...args);

        const transaction = new TransactionBuilder(treasuryAccount, {
            fee: BASE_FEE,
            networkPassphrase: this.networkPassphrase,
        })
            .addOperation(operation)
            .setTimeout(30)
            .build();

        const simulateResponse = await this.server.simulateTransaction(transaction);

        if (rpc.Api.isSimulationError(simulateResponse)) {
            throw new Error(`Simulation failed: ${JSON.stringify(simulateResponse)}`);
        }

        const preparedTransaction = rpc.assembleTransaction(transaction, simulateResponse).build();
        console.log("📝 Transaction created");
        return preparedTransaction;
    }

    /**
     * Submit signed transaction
     */
    async submitTransaction(transaction: any): Promise<any> {
        console.log("📤 Submitting transaction...");

        const response = await this.server.sendTransaction(transaction);
        console.log("status =>", response.status);
        if (response.status === "PENDING") {
            console.log("⏳ Waiting for confirmation...");

            let getResponse = await this.server.getTransaction(response.hash);

            while (getResponse.status === rpc.Api.GetTransactionStatus.NOT_FOUND) {
                await new Promise((resolve) => setTimeout(resolve, 1000));
                getResponse = await this.server.getTransaction(response.hash);
            }

            if (getResponse.status === rpc.Api.GetTransactionStatus.SUCCESS) {
                console.log("✅ Transaction successful!");
                console.log(`📝 Hash: ${response.hash}\n`);
                return { success: true, hash: response.hash };
            } else {
                throw new Error(`Transaction failed: ${JSON.stringify(getResponse)}`);
            }
        } else {
            throw new Error(`Send failed: ${JSON.stringify(response.errorResult, null, 2)}`);
        }
    }
}

// ============================================================================
// USAGE EXAMPLE
// ============================================================================

async function exampleMultiSigPayment() {
    // Initialize
    dotenv.config();
    const multiSigSigner = new MultiSigSigner("https://soroban-testnet.stellar.org", "testnet");

    // Get keypairs (from secrets)
    let aliceKey = process.env.SOURCE_SECRET || "YOUR_SECRET_KEY";
    let bobKey = process.env.BOB_SECRET || "YOUR_SECRET_KEY";
    const aliceKeypair = Keypair.fromSecret(aliceKey);
    const bobKeypair = Keypair.fromSecret(bobKey);

    const treasuryAddress = "GCQCB3VQ5F4SHSDUPX5VCHK7KJ3X4QRT6T5ZFBRJHK4RPR4DMCWDN3IW";

    let args: xdr.ScVal[] = [
        nativeToScVal(treasuryAddress, { type: "address" }),
        nativeToScVal(1, { type: "u64" }),
        nativeToScVal(20, { type: "u128" }),
    ];
    let registryContract: string = "CASPJ2ZGRCSAGFJ4MR6VQJJCBXITBSBYL7SFQOFEGC6LPL3KU67YFLM2";
    // Create and sign transaction
    const transaction = await multiSigSigner.createTransaction(
        treasuryAddress,
        registryContract,
        "set_cut",
        args
    );

    const signedTransaction = await multiSigSigner.signWithMultipleSigner(transaction, [
        aliceKeypair,
        bobKeypair,
    ]);
    // Submit transaction
    const result = await multiSigSigner.submitTransaction(signedTransaction);

    console.log("Payment completed:", result);
}

// ============================================================================
// RUN
// ============================================================================

if (require.main === module) {
    exampleMultiSigPayment().catch((error) => {
        console.error("Fatal error:", error);
        process.exit(1);
    });
}
