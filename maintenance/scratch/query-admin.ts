import { Keypair, Address, TransactionBuilder, Contract, nativeToScVal, Networks, scValToNative } from "@stellar/stellar-sdk";
import { rpc } from "@stellar/stellar-sdk";
import { loadConfig } from "./src/config";

const ALICE_PUBLIC = "GCCN6B7FMRZBH6SZJMGSJUFFCMADTR7HFVRGKTKZ4FYH3F6LKEWOHB5M";
const NETWORK_PASSPHRASE = Networks.TESTNET;

const REGISTRIES = {
    indexing: "CD4KIQBP57CMQKFIA64OXYWYZDDW5MC5MKBHSFB6GAO6I5W6LKSGIXDC",
    stbl_testnet: "CBBQOVF7ET3BGMH44HY6ASC6HJ2OUM253CFPND4ZSUFL73VGIQ2OFGZL",
    dev_testing: "CDM7QI5A4QLOCY5UMP2NAZX2JLB3YJVPY6LTQNXVJW6JA5K2OBVVXND5",
    dev_testing1: "CASPJ2ZGRCSAGFJ4MR6VQJJCBXITBSBYL7SFQOFEGC6LPL3KU67YFLM2",
    v1_1_0: "CDAORGLPGFXPXYBUTRAMP2QDCQKEI25BFUKQS5HP323UUCZSQW4KJPNJ",
};

async function checkAdmin(server: rpc.Server, contractAddress: string, accountAddress: string) {
    try {
        const contract = new Contract(contractAddress);
        const op = contract.call(
            "has_role",
            new Address(accountAddress).toScVal(),
            nativeToScVal("DEFAULT_ADMIN_ROLE", { type: "string" })
        );
        const accountObj = await server.getAccount(accountAddress);
        const tx = new TransactionBuilder(accountObj, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
            .addOperation(op).setTimeout(60).build();
        const sim = await server.simulateTransaction(tx);
        if (!rpc.Api.isSimulationError(sim)) {
            const retval = (sim as rpc.Api.SimulateTransactionSuccessResponse).result?.retval;
            if (retval) {
                return scValToNative(retval);
            }
        }
    } catch (err: any) {}
    return false;
}

async function main() {
    process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0";
    const config = loadConfig();
    const server = new rpc.Server(config.rpcUrl);
    
    console.log(`Checking registered USST contracts across all environments...\n`);
    for (const [envName, regAddr] of Object.entries(REGISTRIES)) {
        try {
            const registerContract = new Contract(regAddr);
            const op = registerContract.call("fetch_usst_token");
            const accountObj = await server.getAccount(ALICE_PUBLIC);
            const tx = new TransactionBuilder(accountObj, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
                .addOperation(op).setTimeout(60).build();
            const sim = await server.simulateTransaction(tx);
            if (!rpc.Api.isSimulationError(sim)) {
                const retval = (sim as rpc.Api.SimulateTransactionSuccessResponse).result?.retval;
                if (retval) {
                    const usstAddr = scValToNative(retval);
                    const isAdmin = await checkAdmin(server, usstAddr, ALICE_PUBLIC);
                    console.log(`- Env ${envName} registry (${regAddr}) -> USST: ${usstAddr} | is Admin? ${isAdmin}`);
                }
            } else {
                console.log(`- Env ${envName} registry (${regAddr}) -> fetch_usst_token simulation failed`);
            }
        } catch (err: any) {
            console.log(`- Env ${envName} registry (${regAddr}) -> Error: ${err.message}`);
        }
    }
}
main().catch(console.error);
