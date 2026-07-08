import {
    Keypair,
    rpc,
    TransactionBuilder,
    BASE_FEE,
    Operation,
    xdr,
    nativeToScVal,
    StrKey,
    Address,
    Contract,
    scValToNative,
    Transaction,
    TimeoutInfinite,
} from "@stellar/stellar-sdk";
import * as fs from "fs";
import * as path from "path";
import { DeploymentManager } from "../deployment-manager";
import { ContractConfig, DeploymentConfig } from "./contracts.configs";
import { loadConfig } from "../config";
// fireblocksClient is loaded lazily — only when SOURCE_SECRET="fireblocks"
let fireblocksAdmin: any;
import { getSignerAddress } from "../fireblocks/getStellarAddress";
import { TransactionOperation, TransferPeerPathType } from "@fireblocks/ts-sdk";
import { checkWasmTtl, fetchWasmHash } from "../validation/fetchWasmInfo";

interface DeploymentResult {
    contractName: string;
    contractAddress: string;
    wasmHash: string;
    caller: string;
    network: string;
    tag: string;
    timestamp: string;
}

// in Seconds
const WAIT_TIME = 60 * 60;
async function sleep(ms: number) {
    return new Promise((r) => setTimeout(r, ms));
}
// ============================================================================
// MULTI-CONTRACT DEPLOYER CLASS
// ============================================================================

class MultiContractDeployer {
    private server: rpc.Server;
    private deployer: Keypair;
    private networkPassphrase: string;
    network: string;
    tag: string;
    deploymentManager: DeploymentManager;
    isFireblocks: boolean;
    isReadonly: boolean;
    deployerAddress: string;
    vaultId: string;
    assetId: string;

    constructor(config: DeploymentConfig) {
        const networkConfig = loadConfig(config.network);
        this.server = new rpc.Server(config.rpcUrl || networkConfig.rpcUrl);
        if (config.deployerSecretKey == "fireblocks") {
            this.isFireblocks = true;
            this.isReadonly = false;
            this.deployer = Keypair.random();
            this.vaultId = process.env.VAULT_ID ? process.env.VAULT_ID : "0";
            if (networkConfig.name == "Mainnet") {
                this.assetId = "XLM";
            } else {
                this.assetId = "XLM_TEST";
            }
            this.deployerAddress = "fireblocks";
        } else if (config.deployerSecretKey === "readonly") {
            // Read-only mode: no signing key, public address supplied separately
            this.isFireblocks = false;
            this.isReadonly = true;
            this.deployer = Keypair.random(); // never used for signing
            this.assetId = "";
            this.vaultId = "";
            this.deployerAddress = config.readonlyAddress ?? "";
        } else {
            this.isFireblocks = false;
            this.isReadonly = false;
            this.deployer = Keypair.fromSecret(config.deployerSecretKey);
            this.assetId = "";
            this.vaultId = "";
            this.deployerAddress = this.deployer.publicKey();
        }

        this.networkPassphrase = networkConfig.networkPassphrase;
        this.network = config.network;
        this.tag = config.tag;
        this.deploymentManager = new DeploymentManager(
            config.deploymentsFilePath || "./deployments.json"
        );

        console.log(`🚀 Multi-Contract Deployer Initialized`);
        console.log(`👤 Deployer: ${this.deployerAddress}`);
        console.log(`🌐 Network: ${config.network}`);
        console.log(`🏷️  Tag: ${config.tag}`);
        console.log(`🔗 RPC: ${config.rpcUrl || networkConfig.rpcUrl}\n`);
    }

    async init() {
        if (this.isFireblocks) {
            ({ fireblocksAdmin } = require("../fireblocks/fireblocksClient"));
            this.deployerAddress = await getSignerAddress(
                fireblocksAdmin,
                this.vaultId,
                this.assetId
            );
        } else if (!this.isReadonly) {
            this.deployerAddress = this.deployer.publicKey();
        }
        // readonly: deployerAddress already set in constructor, leave it unchanged
    }

    /**
     * Read WASM file from disk
     */
    private readWasmFile(wasmPath: string): Buffer {
        const fullPath = path.resolve(wasmPath);
        if (!fs.existsSync(fullPath)) {
            throw new Error(`WASM file not found at: ${fullPath}`);
        }
        console.log(`📂 Reading WASM: ${fullPath}`);
        const wasmBuffer = fs.readFileSync(fullPath);
        console.log(`✅ Loaded (${wasmBuffer.length} bytes)\n`);
        return wasmBuffer;
    }

    private async sendTransactionViaFireblocks(preparedTransaction: Transaction, txnHash: string) {
        const txRes = await fireblocksAdmin.transactions.createTransaction({
            transactionRequest: {
                assetId: this.assetId,
                operation: TransactionOperation.Raw,
                source: {
                    type: TransferPeerPathType.VaultAccount,
                    id: this.vaultId,
                },
                extraParameters: {
                    rawMessageData: {
                        messages: [
                            {
                                content: txnHash,
                            },
                        ],
                    },
                },
                note: `Stellar deployment: Contract Deployment`,
            },
        });

        const tx = txRes.data as any;
        const txId = tx.id;
        console.log(`✅ Transaction created! ID: ${txId}`);
        console.log(`   Initial status: ${tx.status}`);

        // ── Step 2: Wait for completion ───────────────────────────────────────
        console.log("\nStep 2: Waiting for confirmation...");
        await this.waitForCompletion(txId, WAIT_TIME * 1000);

        const res = await fireblocksAdmin.transactions.getTransaction({ txId: txId });
        const fbTx = res.data as any;

        console.log("Signed messages:", JSON.stringify(fbTx.signedMessages, null, 2));

        const fullSig = fbTx.signedMessages?.[0]?.signature?.fullSig;
        if (!fullSig) {
            throw new Error("No signature found in completed Fireblocks tx");
        }
        console.log(`✅ Signature: ${fullSig.substring(0, 20)}...`);

        // ── 2. Inject signature into Stellar transaction ──────────────────────
        const keypair = Keypair.fromPublicKey(this.deployerAddress);
        const decorated = new xdr.DecoratedSignature({
            hint: keypair.signatureHint(),
            signature: Buffer.from(fullSig, "hex"),
        });
        preparedTransaction.signatures.push(decorated);
        let rpcResponse = await this.server.sendTransaction(preparedTransaction); // ✅ on chain
        console.log(
            rpcResponse.errorResult?.ext(),
            rpcResponse.hash,
            rpcResponse.errorResult?.result(),
            rpcResponse.errorResult?.toXDR()
        );
    }
    /**
     * Upload WASM to the network (reusable function)
     */
    async uploadWasm(wasmBuffer: Buffer): Promise<Buffer> {
        console.log("📤 Uploading WASM to network...");

        let callerAddress = Address.fromString(this.getPublicAddress());
        const account = await this.server.getAccount(callerAddress.toString());

        const transaction = new TransactionBuilder(account, {
            fee: BASE_FEE,
            networkPassphrase: this.networkPassphrase,
        })
            .addOperation(Operation.uploadContractWasm({ wasm: wasmBuffer }))
            .setTimeout(TimeoutInfinite)
            .build();

        const simulateResponse = await this.server.simulateTransaction(transaction);

        if (rpc.Api.isSimulationError(simulateResponse)) {
            throw new Error(`Simulation failed: ${JSON.stringify(simulateResponse)}`);
        }

        const preparedTransaction = rpc.assembleTransaction(transaction, simulateResponse).build();

        const txnHash = preparedTransaction.hash().toString("hex");
        console.log("Transaction Hash", txnHash);

        // --------------
        if (this.isFireblocks) {
            await this.sendTransactionViaFireblocks(preparedTransaction, txnHash);
        } else {
            preparedTransaction.sign(this.deployer);
            await this.server.sendTransaction(preparedTransaction);
        }
        // ------------------
        console.log("⏳ Waiting for confirmation...");
        let getResponse = await this.server.getTransaction(txnHash);

        let timeNow = new Date().getTime();
        let waitTill = timeNow + WAIT_TIME * 1000;
        while (
            getResponse.status === rpc.Api.GetTransactionStatus.NOT_FOUND &&
            new Date().getTime() < waitTill
        ) {
            await new Promise((resolve) => setTimeout(resolve, 1000));
            getResponse = await this.server.getTransaction(txnHash);
        }

        if (getResponse.status === rpc.Api.GetTransactionStatus.SUCCESS) {
            const wasmHash = getResponse.returnValue!;
            const wasmHashBuffer = Buffer.from(wasmHash.bytes());
            // const wasmHashBuffer = Buffer.from([...wasmHash.address().contractId()]);

            console.log(`✅ WASM uploaded!`);
            console.log(`📝 Hash: ${wasmHashBuffer.toString("hex")}\n`);

            return wasmHashBuffer;
        } else {
            throw new Error(`Transaction failed: ${JSON.stringify(getResponse)}`);
        }
    }

    /**
     * Upload WASM to the network (reusable function)
     */
    getPublicAddress(): string {
        return this.deployerAddress;
    }

    /**
     * Create contract instance from WASM hash (reusable function)
     */
    async createContractInstance(wasmHash: Buffer, constructorArgs: xdr.ScVal[]): Promise<string> {
        console.log("📝 Creating contract instance...");

        let callerAddress = Address.fromString(this.getPublicAddress());

        const account = await this.server.getAccount(callerAddress.toString());

        const transaction = new TransactionBuilder(account, {
            fee: BASE_FEE,
            networkPassphrase: this.networkPassphrase,
        })
            .addOperation(
                Operation.createCustomContract({
                    wasmHash: wasmHash,
                    address: callerAddress,
                    constructorArgs: constructorArgs,
                })
            )
            .setTimeout(TimeoutInfinite)
            .build();

        const simulateResponse = await this.server.simulateTransaction(transaction);

        if (rpc.Api.isSimulationError(simulateResponse)) {
            throw new Error(`Simulation failed: ${JSON.stringify(simulateResponse)}`);
        }

        const preparedTransaction = rpc.assembleTransaction(transaction, simulateResponse).build();
        const txnHash = preparedTransaction.hash().toString("hex");

        // --------------
        if (this.isFireblocks) {
            await this.sendTransactionViaFireblocks(preparedTransaction, txnHash);
        } else {
            preparedTransaction.sign(this.deployer);
            await this.server.sendTransaction(preparedTransaction);
        }
        // ------------------

        console.log("⏳ Waiting for creation...");
        let getResponse = await this.server.getTransaction(txnHash);

        let timeNow = new Date().getTime();
        let waitTill = timeNow + WAIT_TIME * 1000;
        while (
            getResponse.status === rpc.Api.GetTransactionStatus.NOT_FOUND &&
            new Date().getTime() < waitTill
        ) {
            await new Promise((resolve) => setTimeout(resolve, 1000));
            getResponse = await this.server.getTransaction(txnHash);
        }

        if (getResponse.status === rpc.Api.GetTransactionStatus.SUCCESS) {
            const returnValue = getResponse.returnValue!;
            const contractIdBuffer = Buffer.from(returnValue.address().contractId() as any);
            const contractAddress = StrKey.encodeContract(contractIdBuffer);

            console.log(`✅ Contract created!`);
            console.log(`📍 Address: ${contractAddress}\n`);

            return contractAddress;
        } else {
            throw new Error(`Transaction failed: ${JSON.stringify(getResponse)}`);
        }
    }

    async waitForCompletion(txId: string, maxWaitMs = 120_000) {
        const POLL_INTERVAL = 3000;
        const start = Date.now();

        console.log(`\n⏳ Polling transaction ${txId}...`);

        while (Date.now() - start < maxWaitMs) {
            const res = await fireblocksAdmin.transactions.getTransaction({ txId });
            const tx = res.data as any;
            const status = tx.status;

            console.log(`   Status: ${status}`);

            switch (status) {
                case "COMPLETED":
                    console.log("\n✅ Transaction COMPLETED!");
                    console.log(`   TX Hash : ${tx.txHash ?? "pending"}`);
                    return tx;

                case "FAILED":
                case "REJECTED":
                case "CANCELLED":
                case "BLOCKED":
                    console.error(`\n❌ Transaction ${status}`);
                    console.error(`   Reason : ${tx.subStatus}`);
                    console.error(JSON.stringify(tx, null, 2));
                    return tx;

                default:
                    // SUBMITTED, QUEUED, PENDING_SIGNATURE, BROADCASTING, CONFIRMING — keep polling
                    await sleep(POLL_INTERVAL);
            }
        }

        console.error("❌ Timed out waiting for transaction.");
    }

    /**
     * Initialize contract with custom function and arguments (reusable function)
     */
    async invokeContract(
        contractAddress: string,
        functionName: string,
        args: xdr.ScVal[]
    ): Promise<void> {
        console.log(`🔧 Invoking contract: ${functionName}()`);

        let callerAddress = Address.fromString(this.getPublicAddress());
        const account = await this.server.getAccount(callerAddress.toString());

        const contract = new (require("@stellar/stellar-sdk").Contract)(contractAddress);
        const operation = contract.call(functionName, ...args);

        const transaction = new TransactionBuilder(account, {
            fee: BASE_FEE,
            networkPassphrase: this.networkPassphrase,
        })
            .addOperation(operation)
            .setTimeout(TimeoutInfinite)
            .build();

        const simulateResponse = await this.server.simulateTransaction(transaction);

        if (rpc.Api.isSimulationError(simulateResponse)) {
            throw new Error(`Simulation failed: ${JSON.stringify(simulateResponse)}`);
        }
        let flag = simulateResponse.stateChanges;

        if (flag == undefined) {
            console.log("Skipping Invoke Contract Call due to No State Change");
            return;
        }
        console.log(contractAddress, functionName, "Simulation Done, Sending Transaction OnChain");

        console.log("Approximately Fee", simulateResponse.minResourceFee);

        const preparedTransaction = rpc.assembleTransaction(transaction, simulateResponse).build();

        const txnHash = preparedTransaction.hash().toString("hex");
        console.log("Transaction Hash", txnHash);

        // --------------
        if (this.isFireblocks) {
            await this.sendTransactionViaFireblocks(preparedTransaction, txnHash);
        } else {
            preparedTransaction.sign(this.deployer);
            await this.server.sendTransaction(preparedTransaction);
        }
        // ------------------

        console.log("⏳ Waiting for confirmation...");
        let getResponse = await this.server.getTransaction(txnHash);

        let timeNow = new Date().getTime();
        let waitTill = timeNow + 2 * 60 * 1000;
        while (
            getResponse.status === rpc.Api.GetTransactionStatus.NOT_FOUND &&
            new Date().getTime() < waitTill
        ) {
            await new Promise((resolve) => setTimeout(resolve, 1000));
            getResponse = await this.server.getTransaction(txnHash);
        }

        if (getResponse.status === rpc.Api.GetTransactionStatus.SUCCESS) {
            console.log(`✅ Contract Execution Completed! ${txnHash}\n`);
        } else {
            throw new Error(`Send failed: ${getResponse.status}`);
        }
    }

    async getCurrentLedgerSequence(): Promise<number> {
        const latestLedger = await this.server.getLatestLedger();
        return latestLedger.sequence;
    }

    async readContract(
        contractAddress: string,
        functionName: string,
        args: xdr.ScVal[] = []
    ): Promise<any> {
        try {
            console.log(`📖 Reading function: ${functionName}`);

            // Build the operation
            const contract = new Contract(contractAddress);
            const operation = contract.call(functionName, ...args);

            // Get caller account for building transaction (needed even for reads)
            let callerAddress = Address.fromString(this.getPublicAddress());
            const account = await this.server.getAccount(callerAddress.toString());

            // Build transaction
            const transaction = new TransactionBuilder(account, {
                fee: BASE_FEE,
                networkPassphrase: this.networkPassphrase,
            })
                .addOperation(operation)
                .setTimeout(TimeoutInfinite)
                .build();

            // Simulate the transaction to get the result
            const simulateResponse = await this.server.simulateTransaction(transaction);

            if (rpc.Api.isSimulationError(simulateResponse)) {
                throw new Error(`Simulation failed: ${JSON.stringify(simulateResponse)}`);
            }

            if (!simulateResponse.result) {
                throw new Error("No result returned from simulation");
            }

            // Convert the result to native JavaScript types
            const resultValue = simulateResponse.result.retval;
            const nativeResult = scValToNative(resultValue);

            console.log(`✅ Read successful`);
            console.log(`📊 Result:`, nativeResult);
            console.log();

            return nativeResult;
        } catch (error) {
            console.error(`❌ Read failed:`, error);
            throw error;
        }
    }

    /**
     * Fetch Wasm Code (main reusable function)
     */
    async readWasmCode(contractAddress: string): Promise<any> {
        try {
            console.log(`📖 Contract Wasm Information: ${contractAddress}`);

            let washHash = await fetchWasmHash(this.server, contractAddress);

            let wasmHashTtl = await checkWasmTtl(this.server, washHash);

            console.log(`  WASM HASH: ${washHash}`);
            console.log(`  ExpiresAt: ${wasmHashTtl.expiresAt}`);
            console.log(`  daysLeft: ${wasmHashTtl.daysLeft}`);
            console.log(`  Found: ${wasmHashTtl.found}\n`);
        } catch (error) {
            console.error(`❌ Read failed:`, error);
            throw error;
        }
    }

    /**
     * Convert JavaScript values to ScVal with type hints
     */
    private toScVal(value: any, type?: string): xdr.ScVal {
        if (type) {
            return nativeToScVal(value, { type: type as any });
        }
        return nativeToScVal(value);
    }

    /**
     * Deploy a single contract (main reusable function)
     */
    async deployContract(
        contractConfig: ContractConfig,
        skipConfirmation: boolean = false
    ): Promise<DeploymentResult> {
        try {
            console.log("=".repeat(80));
            console.log(`🚀 Deploying: ${contractConfig.name}`);
            console.log("=".repeat(80) + "\n");

            let isDeploymentPresent = this.deploymentManager.getDeployment(
                this.tag,
                this.network,
                contractConfig.name
            );
            if (isDeploymentPresent !== null) {
                console.log(
                    `⚠️  ${contractConfig.name} is already Deployed. Address => ${isDeploymentPresent.address}`
                );
                const confirmed = await this.deploymentManager.promptConfirmation(
                    "Do you want to do this deployment again?"
                );
                if (!confirmed) {
                    console.log("❌ Deployment update cancelled.\n");
                    const skippedDeployment: DeploymentResult = {
                        contractName: contractConfig.name,
                        contractAddress: isDeploymentPresent.address,
                        wasmHash: isDeploymentPresent.wasmCodeHash,
                        caller: this.deployerAddress,
                        network: this.network,
                        tag: this.tag,
                        timestamp: isDeploymentPresent.lastUpdatedAt,
                    };
                    return skippedDeployment;
                }
            }

            // Step 1: Read WASM
            const wasmBuffer = this.readWasmFile(contractConfig.wasmPath);

            // Step 2: Upload WASM
            const wasmHash = await this.uploadWasm(wasmBuffer);

            // Step 3: Create contract instance
            let constructorArgs: xdr.ScVal[] = [];
            for (let index = 0; index < contractConfig.initArgs?.length; index++) {
                constructorArgs.push(
                    nativeToScVal(contractConfig.initArgs[index].value, {
                        type: contractConfig.initArgs[index].type,
                    })
                );
            }
            const contractAddress = await this.createContractInstance(wasmHash, constructorArgs);

            // Step 5: Save to deployment manager
            const wasmHashHex = wasmHash.toString("hex");
            await this.deploymentManager.addDeployment(
                this.tag,
                this.network,
                contractConfig.name,
                contractAddress,
                wasmHashHex,
                this.deployerAddress,
                skipConfirmation
            );

            const result: DeploymentResult = {
                contractName: contractConfig.name,
                contractAddress,
                wasmHash: wasmHashHex,
                caller: this.deployerAddress,
                network: this.network,
                tag: this.tag,
                timestamp: new Date().toISOString(),
            };

            console.log("=".repeat(80));
            console.log(`✅ ${contractConfig.name} deployed successfully!`);
            console.log("=".repeat(80) + "\n");

            return result;
        } catch (error) {
            console.error(`❌ Failed to deploy ${contractConfig.name}:`, error);
            throw error;
        }
    }

    /**
     * Migrate a single contract (main reusable function)
     */
    async upgradeContractInstance(
        contractConfig: ContractConfig,
        skipConfirmation: boolean = false
    ): Promise<void> {
        try {
            console.log("=".repeat(80));
            console.log(`🚀 Migrating: ${contractConfig.name}`);
            console.log("=".repeat(80) + "\n");

            let upgraderContract = this.deploymentManager.getDeployment(
                this.tag,
                this.network,
                "upgrader-Contract"
            );
            if (upgraderContract === null) {
                console.log(`⚠️  ${contractConfig.name} is not found in Deployed Contracts List`);
                console.log("❌ Migration process cancelled.\n");
                return;
            }

            let contractToBeMigrated = this.deploymentManager.getDeployment(
                this.tag,
                this.network,
                contractConfig.name
            );
            if (contractToBeMigrated === null) {
                console.log(`⚠️  ${contractConfig.name} is not found in Deployed Contracts List`);
                console.log("❌ Migration process cancelled.\n");
                return;
            }

            console.log(`⚠️  We are trying to Migrate the contract with following details`);
            console.log(`⚠️  Caller => ${this.deployerAddress}`);
            console.log(`⚠️  Contract Name => ${contractConfig.name}`);
            console.log(`⚠️  Contract Address => ${contractToBeMigrated.address}`);
            console.log(`⚠️  Contract WasmPath => ${contractConfig.wasmPath}`);
            console.log(`⚠️  Upgrade Args => ${contractConfig.initArgs}`);
            const confirmed = await this.deploymentManager.promptConfirmation(
                "Do you want to continue with Migration?"
            );
            if (!confirmed) {
                console.log("❌ Migration process cancelled.\n");
                return;
            }

            // Step 1: Read WASM
            const wasmBuffer = this.readWasmFile(contractConfig.wasmPath);

            // Step 2: Upload WASM
            const wasmHash = await this.uploadWasm(wasmBuffer);

            // Step 3: Create contract instance
            let constructorArgs: xdr.ScVal[] = [];
            constructorArgs.push(nativeToScVal(this.deployerAddress, { type: "address" }));
            constructorArgs.push(nativeToScVal(contractToBeMigrated.address, { type: "address" }));
            constructorArgs.push(nativeToScVal(Buffer.from(wasmHash), { type: "bytes" }));
            for (let index = 0; index < contractConfig.initArgs?.length; index++) {
                constructorArgs.push(
                    nativeToScVal(contractConfig.initArgs[index].value, {
                        type: contractConfig.initArgs[index].type,
                    })
                );
            }
            console.log(
                upgraderContract.address,
                this.deployerAddress,
                contractToBeMigrated.address
            );
            await this.invokeContract(
                upgraderContract.address,
                "upgrade_contract",
                constructorArgs
            );

            // Step 5: Save to deployment manager
            const wasmHashHex = wasmHash.toString("hex");
            await this.deploymentManager.addDeployment(
                this.tag,
                this.network,
                contractConfig.name,
                contractToBeMigrated.address,
                wasmHashHex,
                this.deployerAddress,
                skipConfirmation
            );

            console.log("=".repeat(80));
            console.log(`✅ ${contractConfig.name} deployed successfully!`);
            console.log("=".repeat(80) + "\n");

            return;
        } catch (error) {
            console.error(`❌ Failed to deploy ${contractConfig.name}:`, error);
            throw error;
        }
    }

    /**
     * Deploy multiple contracts in sequence
     */
    async deployMultipleContracts(
        contracts: ContractConfig[],
        skipConfirmation: boolean = false
    ): Promise<DeploymentResult[]> {
        console.log("🚀 Starting multi-contract deployment");
        console.log(`📦 Total contracts: ${contracts.length}\n`);

        const results: DeploymentResult[] = [];

        for (let i = 0; i < contracts.length; i++) {
            console.log(`\n📋 Progress: ${i + 1}/${contracts.length}`);
            const result = await this.deployContract(contracts[i], skipConfirmation);
            results.push(result);
        }

        console.log("\n" + "=".repeat(80));
        console.log("🎉 All contracts deployed successfully!");
        console.log("=".repeat(80) + "\n");

        // Display summary
        console.log("📊 Deployment Summary:");
        console.log("-".repeat(80));
        for (const result of results) {
            console.log(`✅ ${result.contractName}`);
            console.log(`   Address: ${result.contractAddress}`);
            console.log(`   WASM Hash: ${result.wasmHash}`);
        }
        console.log("-".repeat(80) + "\n");

        return results;
    }
}

export { MultiContractDeployer, DeploymentResult };
