import { Keypair, Address, TransactionBuilder, Contract, nativeToScVal, Networks, scValToNative } from "@stellar/stellar-sdk";
import { rpc } from "@stellar/stellar-sdk";
import { loadConfig } from "./src/config";

const ALICE_PUBLIC = "GBB3O2TXWCWKJ5PPORXY3BCIL6XIEMDVYJBQWWIWLY4BTHRQKOZDQ3WJ";
const NETWORK_PASSPHRASE = Networks.TESTNET;
const REGISTER_CONTRACT = "CD4KIQBP57CMQKFIA64OXYWYZDDW5MC5MKBHSFB6GAO6I5W6LKSGIXDC";

async function main() {
    process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0";
    const config = loadConfig();
    const server = new rpc.Server(config.rpcUrl);

    console.log(`Querying assets from Registry Contract: ${REGISTER_CONTRACT}`);
    try {
        const register = new Contract(REGISTER_CONTRACT);
        const account = await server.getAccount(ALICE_PUBLIC);

        // Fetch counter
        const counterOp = register.call("fetch_counter");
        let tx = new TransactionBuilder(account, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
            .addOperation(counterOp).setTimeout(60).build();
        const counterSim = await server.simulateTransaction(tx);
        if (rpc.Api.isSimulationError(counterSim)) {
            console.error("Counter simulation failed:", (counterSim as any).error);
            return;
        }
        const counter = Number(scValToNative(counterSim.result!.retval!));
        console.log(`Total registered assets: ${counter}`);

        for (let i = 1; i <= counter; i++) {
            const assetOp = register.call("fetch_asset_data", nativeToScVal(BigInt(i), { type: "u64" }));
            const assetTx = new TransactionBuilder(account, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
                .addOperation(assetOp).setTimeout(60).build();
            const assetSim = await server.simulateTransaction(assetTx);
            if (!rpc.Api.isSimulationError(assetSim)) {
                const assetData = scValToNative(assetSim.result!.retval!);
                if (assetData) {
                    console.log(`\nAsset #${i}:`);
                    console.log(`- Name: ${assetData.name}`);
                    console.log(`- Description: ${assetData.description}`);
                    console.log(`- Token Contract Address: ${assetData.token}`);
                    console.log(`- Status: ${assetData.status}`);
                    
                    // Check if Alice has DEFAULT_ADMIN_ROLE on this token contract
                    try {
                        const tokenContract = new Contract(assetData.token);
                        const roleOp = tokenContract.call(
                            "has_role",
                            new Address(ALICE_PUBLIC).toScVal(),
                            nativeToScVal("DEFAULT_ADMIN_ROLE", { type: "string" })
                        );
                        const roleTx = new TransactionBuilder(account, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
                            .addOperation(roleOp).setTimeout(60).build();
                        const roleSim = await server.simulateTransaction(roleTx);
                        if (!rpc.Api.isSimulationError(roleSim)) {
                            const isAdmin = scValToNative(roleSim.result!.retval!);
                            console.log(`- Alice is Admin? ${isAdmin}`);
                        } else {
                            console.log(`- Failed to check admin role (Simulation Error)`);
                        }
                    } catch (e: any) {
                        console.log(`- Error checking role: ${e.message}`);
                    }
                }
            } else {
                console.error(`Asset #${i} simulation failed:`, (assetSim as any).error);
            }
        }
    } catch (err: any) {
        console.error("Error in main:", err.message);
    }
}

main().catch(console.error);
