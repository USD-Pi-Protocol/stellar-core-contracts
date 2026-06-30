import { rpc } from "@stellar/stellar-sdk";
const server = new rpc.Server("https://soroban-testnet.stellar.org");
async function main() {
    process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0";
    const res = await server.getTransaction("8b78d5df203e71d208a4e86e8b242fe47320eccc6435fad3ab27e651787423e1");
    const resultXdr = (res as any).resultXdr;
    const opResults = resultXdr.result().results();
    const invokeResult = opResults[0].tr().invokeHostFunctionResult();
    const successVal = invokeResult.success();
    console.log("type of successVal:", typeof successVal);
    console.log("successVal constructor:", successVal.constructor.name);
    console.log("is ScVal?", successVal.switch !== undefined);
}
main();
