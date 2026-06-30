import { rpc } from "@stellar/stellar-sdk";
import { loadConfig } from "../src/config";

async function main() {
    const config = loadConfig();
    const server = new rpc.Server(config.rpcUrl);
    const txHash = "2bf018a6a4278cb5b3e5140d80369fb353f765563ce15e79fbcbce0efa83d424";
    console.log(`Fetching transaction ${txHash}...`);
    const res = await server.getTransaction(txHash) as any;
    console.log("Response keys:", Object.keys(res));
    console.log("Status:", res.status);
    console.log("resultXdr type:", typeof res.resultXdr);
    console.log("resultXdr constructor:", res.resultXdr?.constructor?.name);
    console.log("resultXdr raw:", res.resultXdr);
    if (res.resultXdr && typeof res.resultXdr === "object") {
        try {
            console.log("resultXdr base64:", res.resultXdr.toXDR("base64"));
        } catch (e: any) {
            console.log("toXDR failed:", e.message);
        }
    }
}
main().catch(console.error);
