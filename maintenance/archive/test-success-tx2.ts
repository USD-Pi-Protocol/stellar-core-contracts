import { rpc, xdr, scValToNative } from "@stellar/stellar-sdk";

const server = new rpc.Server("https://soroban-testnet.stellar.org");
async function main() {
    process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0";
    const res = await server.getTransaction("7b37553f65b9255b7310793818af409369bb048b4e6047497eb905ca6a2eff8a");
    const resultXdrStr = (res as any).resultXdr.toXDR("base64");
    const txResult = xdr.TransactionResult.fromXDR(resultXdrStr, "base64");
    
    const opResults = txResult.result().results();
    const invokeResult = opResults[0].tr().invokeHostFunctionResult();
    const successVal = invokeResult.success() as Buffer;
    
    console.log("Success Buffer:", successVal);
    console.log("Hex:", successVal.toString("hex"));
}
main();
