import { rpc, Contract, nativeToScVal, Address, scValToNative } from "@stellar/stellar-sdk";
import { loadConfig } from "../../src/config/config";

async function main() {
    const config = loadConfig();
    const server = new rpc.Server(config.rpcUrl);
    
    // Issuer1
    const ISSUER = "CBY56LQZ3RHIODXWILE5BGZOMPYKQH3LPWDJI4HVWZS4JR4ITWA4JU4Y";
    
    // We can't directly read vault data, but wait, `stbl-register` might have a getter?
    // Wait, let's just use `stellar contract read` if it exists. 
    // Actually, vault data is stored with DataKey::Vault
}
main().catch(console.error);
