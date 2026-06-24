import { rpc, xdr } from "@stellar/stellar-sdk";
const server = new rpc.Server("https://soroban-testnet.stellar.org");
async function main() {
    process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0";
    const res = await server.getTransaction("6c0d7cc1ed412a7c6334dfce391cde134673dbceec77daf838431a94f6657284");
    if (res.status === "FAILED") {
        const resultXdrStr = (res as any).resultXdr.toXDR("base64");
        const txResult = xdr.TransactionResult.fromXDR(resultXdrStr, "base64");
        console.log(JSON.stringify(txResult, null, 2));
    }
}
main();
