import { rpc, xdr, scValToNative } from "@stellar/stellar-sdk";

const server = new rpc.Server("https://soroban-testnet.stellar.org");
async function main() {
    process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0";
    const res = await server.getTransaction("7b37553f65b9255b7310793818af409369bb048b4e6047497eb905ca6a2eff8a");
    const resultXdr = (res as any).resultXdr;
    const opResults = resultXdr.result().results();
    const invokeResult = opResults[0].tr().invokeHostFunctionResult();
    const successVal = invokeResult.success();
    console.log("type of successVal:", typeof successVal);
    console.log("constructor:", successVal.constructor.name);
    console.log("Is buffer?", Buffer.isBuffer(successVal));
    
    // Now let's try the extraction
    try {
        const pureScVal = xdr.ScVal.fromXDR(successVal as Buffer);
        console.log("fromXDR worked:", pureScVal);
    } catch (e: any) {
        console.log("fromXDR failed:", e.message);
        console.log("Let's try scValToNative(successVal) directly!");
        console.log("scValToNative:", scValToNative(successVal));
    }
}
main();
