import {
    Keypair, Address, TransactionBuilder, Contract,
    nativeToScVal, Networks, scValToNative, xdr
} from "@stellar/stellar-sdk";
import { rpc } from "@stellar/stellar-sdk";
import { loadConfig } from "../../src/config/config";

const ALICE_SECRET = "SCTV3GL5KVKO7AOYDW42X3YTA36DVVL3VRSTUDSLTSHPO2KUHFNFFZGT";
const NETWORK_PASSPHRASE = Networks.TESTNET;

const RWA_CONTRACTS = [
    { name: "MockRWA-1-Contract", address: "CCZLSATAITMK3XVD5KXQILQYNQUXCDDMD3UGNT4ITW6RD6DVXURCLVGO" },
    { name: "MockRWA-2-Contract", address: "CBY2T2A6KQDPRQNJEDC5ULRVLJMS5VNGREZTTGEFIKZFXCCBD57DNKQY" },
    { name: "MockRWA-3-Contract", address: "CAGXQWTCX7IILCYOWEZBBNCBIS5ANH23JLMQSR7PK2Q5WJSO6YAKVSMW" },
    { name: "MockRWA-4-Contract", address: "CAQLUKBLC5SFJFMF76HIEVYL7CDHW2YWSAYR4COVB6J7Z5EVYDZMSRPA" },
    { name: "Ondo U.S. Dollar Yield-Contract", address: "CBAX3ONV37WHSEUM4TOM3CZOPHNYDZXYSOQNCMK2DJB4YG2WQFFBEFIV" },
    { name: "Franklin OnChain U.S. Government Money Fund-Contract", address: "CCWNM3F6256F6QMBGD5DQVKCI2DSA2PSNKGUWJPJ73GJX2FRMWGYIRHU" }
];

async function main() {
    process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0";
    const config = loadConfig();
    const server = new rpc.Server(config.rpcUrl);
    const keypair = Keypair.fromSecret(ALICE_SECRET);
    const alice = keypair.publicKey();

    console.log(`Alice Account: ${alice}`);
    console.log(`Checking RWA Balances on network: ${config.network}\n`);

    for (const rwa of RWA_CONTRACTS) {
        try {
            const account = await server.getAccount(alice);
            const contract = new Contract(rwa.address);
            const op = contract.call("balance", new Address(alice).toScVal());
            const tx = new TransactionBuilder(account, { fee: "100000", networkPassphrase: NETWORK_PASSPHRASE })
                .addOperation(op).setTimeout(60).build();
            const sim = await server.simulateTransaction(tx);
            if (!rpc.Api.isSimulationError(sim)) {
                const retval = (sim as rpc.Api.SimulateTransactionSuccessResponse).result?.retval;
                if (retval) {
                    const balance = scValToNative(retval);
                    console.log(`✅ ${rwa.name} (${rwa.address}): Balance = ${balance}`);
                } else {
                    console.log(`❓ ${rwa.name} (${rwa.address}): Simulation success but no return value`);
                }
            } else {
                console.log(`❌ ${rwa.name} (${rwa.address}): Simulation failed: ${sim.error}`);
            }
        } catch (err: any) {
            console.log(`❌ ${rwa.name} (${rwa.address}): Error: ${err.message}`);
        }
    }
}

main().catch(console.error);
