import { rpc } from "@stellar/stellar-sdk";
const server = new rpc.Server("https://soroban-testnet.stellar.org");
async function main() {
    process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0";
    const res = await server.getTransaction("8b78d5df203e71d208a4e86e8b242fe47320eccc6435fad3ab27e651787423e1");
    console.log("type of resultXdr:", typeof (res as any).resultXdr);
    console.log("type of resultMetaXdr:", typeof (res as any).resultMetaXdr);
}
main();
