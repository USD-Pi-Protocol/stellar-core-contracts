import { rpc, xdr, scValToNative } from "@stellar/stellar-sdk";

const server = new rpc.Server("https://soroban-testnet.stellar.org");
async function main() {
    process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0";
    const history = await server.getEvents({
        startLedger: 3120000,
        filters: [
            { type: "contract", contractIds: ["CBY56LQZ3RHIODXWILE5BGZOMPYKQH3LPWDJI4HVWZS4JR4ITWA4JU4Y"] }
        ]
    });
    
    // get a recent tx
    console.log(history.events[0]);
}
main();
