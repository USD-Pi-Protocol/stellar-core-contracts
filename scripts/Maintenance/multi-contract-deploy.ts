import fetch from "node-fetch";
import { 
    Address, 
    Asset, 
    Contract, 
    Keypair, 
    Networks, 
    rpc,
    TransactionBuilder, 
    scValToNative, 
    xdr,
    nativeToScVal,
    Operation
} from "@stellar/stellar-sdk";
export interface DeploymentConfig {
    network: string;
    deployerSecretKey: string;
    rpcUrl: string;
}

export class MultiContractDeployer {
    private config: DeploymentConfig;
    private server: rpc.Server;
    private keypair: Keypair;

    constructor(config: DeploymentConfig) {
        this.config = config;
        const rpcUrl = config.rpcUrl || (config.network === "testnet" 
            ? "https://soroban-testnet.stellar.org" 
            : "https://soroban-rpc.stellar.org");
        this.server = new rpc.Server(rpcUrl);
        this.keypair = Keypair.fromSecret(config.deployerSecretKey);
    }

    async getTTL(contractId: string): Promise<number | null> {
        const key = xdr.LedgerKey.contractData(new xdr.LedgerKeyContractData({
            contract: new Address(contractId).toScAddress(),
            key: xdr.ScVal.scvLedgerKeyContractInstance(),
            durability: xdr.ContractDataDurability.persistent()
        }));

        const body = {
            jsonrpc: "2.0",
            id: 1,
            method: "getLedgerEntries",
            params: { keys: [key.toXDR("base64")] }
        };

        for (let attempt = 1; attempt <= 3; attempt++) {
            try {
                const response = await fetch(this.server.serverURL.toString(), {
                    method: "POST",
                    body: JSON.stringify(body),
                    headers: { "Content-Type": "application/json" }
                }).then(r => r.json());

                if (response.result && response.result.entries && response.result.entries[0]) {
                    return response.result.entries[0].liveUntilLedgerSeq || response.result.entries[0].liveUntilLedger;
                }
                return null;
            } catch (e: any) {
                if (attempt === 3) {
                    console.error(`  [Error] [TTL Check] Failed permanently for ${contractId.slice(0,8)}. Error: ${e.message} URL: ${this.server.serverURL.toString()}`);
                    return null;
                }
                console.warn(`  [Warning] [TTL Check] Network hiccup (Attempt ${attempt}/3) for ${contractId.slice(0,8)}. Error: ${e.message}. Retrying...`);
                await new Promise(r => setTimeout(r, 2000));
            }
        }
        return null;
    }

    async extendWasm(wasmHash: Buffer): Promise<void> {
        const network = this.config.network === "testnet" ? "testnet" : "public";
        const cmd = `npx -y stellar-cli contract extend --wasm-hash ${wasmHash.toString("hex")} --source-secret ${this.keypair.secret()} --network ${network} --ledgers-to-extend 500000`;
        
        console.log(`  [Smart] Extending WASM Hash: ${wasmHash.toString("hex").slice(0, 8)}...`);
        try {
            const { execSync } = require("child_process");
            execSync(cmd, { stdio: 'pipe', env: { ...process.env, NODE_TLS_REJECT_UNAUTHORIZED: "0" } });
            console.log(`  [OK] WASM code extended.`);
        } catch (e) {
            console.warn(`  [Notice] WASM extension skipped.`);
        }
    }

    async invokeContract(contractId: string, functionName: string, args: xdr.ScVal[] = []): Promise<boolean> {
        // 1. Get the current TTL of the Contract Instance
        let ttlDisplay = "UNKNOWN";
        try {
            const currentTTL = await this.getTTL(contractId);
            ttlDisplay = currentTTL ? `${currentTTL} ledgers` : "UNKNOWN";
        } catch (e) {}
        
        console.log(`  [Check] ${functionName} on ${contractId.slice(0, 8)}... (Instance TTL: ${ttlDisplay})`);

        const contract = new Contract(contractId);
        const networkPassphrase = this.config.network === "testnet" ? Networks.TESTNET : Networks.PUBLIC;

        for (let attempt = 1; attempt <= 3; attempt++) {
            try {
                // 1. Fetch latest account state for sequence number
                const account = await this.server.getAccount(this.keypair.publicKey());

                // 2. Build the transaction
                let tx = new TransactionBuilder(account, {
                    fee: "100000", 
                    networkPassphrase,
                })
                .addOperation(contract.call(functionName, ...args))
                .setTimeout(30)
                .build();

                // 3. Simulate & Prepare (Sets fees and resource footprint)
                tx = await this.server.prepareTransaction(tx);

                // 4. Sign and Submit
                tx.sign(this.keypair);
                const sendResp = await this.server.sendTransaction(tx);

                if (sendResp.status === "PENDING") {
                    // 5. Poll for result
                    let status = "PENDING";
                    let getResp: any;
                    for (let i = 0; i < 15; i++) {
                        await new Promise(r => setTimeout(r, 2000));
                        getResp = await this.server.getTransaction(sendResp.hash);
                        status = getResp.status;
                        if (status === "SUCCESS" || status === "FAILED") break;
                    }

                    if (status === "SUCCESS") {
                        console.log(`  [OK] Hash: ${sendResp.hash} | Ledger: ${(getResp as any).ledger}`);
                        return true;
                    } else {
                        throw new Error(`Transaction failed with status: ${status}`);
                    }
                } else {
                    const errorDetails = (sendResp as any).errorResultXdr || "No details";
                    throw new Error(`Send failed with status: ${sendResp.status}. Details: ${errorDetails}`);
                }

            } catch (e: any) {
                const errorMsg = e.response?.data?.error?.message || e.message || "Unknown error";
                if (errorMsg.includes("Error(Contract,") || errorMsg.includes("HostError")) {
                    console.error(`  [Error] Contract execution error: ${errorMsg}. Skipping retries.`);
                    throw e;
                }
                if (attempt === 3) {
                    console.error(`  [Error] Failed to extend state after 3 attempts: ${errorMsg}`);
                    return false;
                }
                console.warn(`  [Warning] Network hiccup (Attempt ${attempt}/3). Error: ${errorMsg}. Retrying in 5s...`);
                await new Promise(r => setTimeout(r, 5000));
            }
        }
        return false;
    }

    async readContract(contractId: string, functionName: string, args: xdr.ScVal[] = []): Promise<any> {
        const contract = new Contract(contractId);
        const source = await this.server.getAccount(this.keypair.publicKey());
        const tx = new TransactionBuilder(source, {
            fee: "100",
            networkPassphrase: this.config.network === "testnet" ? Networks.TESTNET : Networks.PUBLIC,
        })
        .addOperation(contract.call(functionName, ...args))
        .setTimeout(30)
        .build();

        // RAW JSON-RPC Bypass
        const body = {
            jsonrpc: "2.0",
            id: 1,
            method: "simulateTransaction",
            params: { transaction: tx.toXDR() }
        };

        const response = await fetch(this.server.serverURL.toString(), {
            method: "POST",
            body: JSON.stringify(body),
            headers: { "Content-Type": "application/json" }
        }).then(r => r.json()) as any;

        if (response.result && response.result.results && response.result.results[0]) {
            const retval = xdr.ScVal.fromXDR(response.result.results[0].xdr, "base64");
            return scValToNative(retval);
        }
        return null;
    }

    async getWasmHash(contractId: string): Promise<Buffer | null> {
        const ledgerKey = xdr.LedgerKey.contractData(new xdr.LedgerKeyContractData({
            contract: new Address(contractId).toScAddress(),
            key: xdr.ScVal.scvLedgerKeyContractInstance(),
            durability: xdr.ContractDataDurability.persistent()
        }));

        const response = await this.server.getLedgerEntries(ledgerKey);
        if (response.entries && response.entries[0]) {
            const entry = response.entries[0].val.contractData();
            const instance = entry.val().instance();
            if (instance.executable().switch().value === xdr.ContractExecutableType.contractExecutableWasm().value) {
                return instance.executable().wasmHash();
            }
        }
        return null;
    }

/*
    async discoverUsersFromEvents(contractId: string, ledgerLookback: number = 10000): Promise<string[]> {
        const users = new Set<string>();
        try {
            // Using 'any' to bypass strict type checking if getLatestLedger is missing in types
            const server = this.server as any;
            let startLedger = 1;
            
            try {
                const latestLedger = await server.getLatestLedger() as any;
                if (latestLedger && latestLedger.sequence) {
                    startLedger = Math.max(1, latestLedger.sequence - ledgerLookback);
                }
            } catch (e) {
                console.warn("  ⚠️ Could not fetch latest ledger sequence, starting from ledger 1.");
            }

            let response: any = { events: [] };
            try {
                response = await server.getEvents({
                    startLedger: startLedger,
                    filters: [
                        {
                            contractIds: [contractId],
                            type: "contract"
                        }
                    ],
                    limit: 100
                });

                for (const event of response.events) {
                    // Logic for event processing
                }
            } catch (e) {
                console.warn(`  ⚠️  Event discovery fetch failed for ${contractId.slice(0,8)}.`);
            }
        } catch (e) {
            console.warn(`  ⚠️  Event discovery failed for ${contractId.slice(0,8)}: RPC nodes often prune event history.`);
        }
        return Array.from(users);
    }
*/
}
