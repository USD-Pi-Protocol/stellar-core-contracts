import { rpc, xdr } from "@stellar/stellar-sdk";
const server = new rpc.Server("https://soroban-testnet.stellar.org");
async function main() {
    process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0";
    const res = await server.getTransaction("c05d1f0c5f8db2092a3493a89b5aa46748d3a5f331b399e3621263021f56e9a6");
    console.log(res.status);
    if (res.status === "SUCCESS") {
        const resultXdrStr = (res as any).resultXdr.toXDR("base64");
        const txResult = xdr.TransactionResult.fromXDR(resultXdrStr, "base64");
        console.log("SUCCESS on chain");
    } else {
        console.log("FAILED on chain");
    }
}
main();
