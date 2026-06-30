import { rpc, scValToNative } from "@stellar/stellar-sdk";

const server = new rpc.Server("https://soroban-testnet.stellar.org");
async function main() {
    process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0";
    const res = await server.getTransaction("7b37553f65b9255b7310793818af409369bb048b4e6047497eb905ca6a2eff8a");
    const anyRes = res as any;
    console.log(Object.keys(anyRes));
    console.log("returnValue:", anyRes.returnValue);
    if (anyRes.returnValue) {
        console.log("scValToNative:", scValToNative(anyRes.returnValue));
    }
}
main();
