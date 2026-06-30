import { rpc, Contract, Address, scValToNative } from "@stellar/stellar-sdk";
import { loadConfig } from "../../src/config/config";

async function run() {
    const server = new rpc.Server("https://soroban-testnet.stellar.org");
    const contract = new Contract("CBLF2GHBIBQZS4AJGPH2A34LBINP23EUHHW4CBYUJWPE7LD4GUG7ELCB"); // Franklin
    const op = contract.call("balance", new Address("CBY56LQZ3RHIODXWILE5BGZOMPYKQH3LPWDJI4HVWZS4JR4ITWA4JU4Y").toScVal()); // Issuer1
    
    // simulate
    const dummy = "GDIQEQJXQ2LQZ6A4EWCRGF2KKGL3KSMLRUCERFRCNGBJIQXWT5ST73ER";
    const { TransactionBuilder, Networks, Keypair, Account } = require("@stellar/stellar-sdk");
    const tx = new TransactionBuilder(new Account(dummy, "0"), { fee: "100000", networkPassphrase: Networks.TESTNET })
        .addOperation(op).setTimeout(60).build();
    const sim = await server.simulateTransaction(tx);
    const retval = (sim as any).result?.retval;
    if (retval) console.log("Issuer1 Franklin Balance: " + scValToNative(retval));
    else console.log(sim);
}
run();
