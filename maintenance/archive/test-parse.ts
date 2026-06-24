import { rpc, xdr, scValToNative } from "@stellar/stellar-sdk";
const server = new rpc.Server("https://soroban-testnet.stellar.org");
async function main() {
    process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0";
    const res = await server.getTransaction("0c529b264a6f1be6d744d367a85ea8f2f9a3dfee38297a5f6aec349796c735f7"); // The mint tx that succeeded
    const resultXdr = (res as any).resultXdr;
    console.log("resultXdr is:", resultXdr.constructor.name);
    if (resultXdr.toXDR) {
        console.log("Has toXDR");
    }
}
main();
