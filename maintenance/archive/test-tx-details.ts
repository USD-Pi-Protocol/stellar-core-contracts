import { rpc, xdr } from "@stellar/stellar-sdk";

const server = new rpc.Server("https://soroban-testnet.stellar.org");
async function main() {
    process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0";
    const res = await server.getTransaction("7b37553f65b9255b7310793818af409369bb048b4e6047497eb905ca6a2eff8a");
    const envelope = xdr.TransactionEnvelope.fromXDR((res as any).envelopeXdr.toXDR("base64"), "base64");
    const op = envelope.v1().tx().operations()[0];
    const invokeOp = op.body().invokeHostFunctionOp();
    const func = invokeOp.hostFunction().invokeContract();
    console.log("Function name:", func.functionName().toString("utf8"));
}
main();
