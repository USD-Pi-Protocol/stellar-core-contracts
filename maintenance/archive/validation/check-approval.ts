import { rpc, Contract, Address, nativeToScVal } from "@stellar/stellar-sdk";
import { loadConfig } from "../../src/config/config";

const YLD_TOKEN = "CDCUSDOREN2RZAVAHYXRCGV4KTXKAOTFZMCMZ33USZHVEFE2UK24GWLA";
const CORE_CONTRACT = "CDZZYW2B7L6NROIQIPDBBVJURAL3ZSWRB63DQSC5JYBTOGGFY6KHC56Q";

async function checkApproval() {
    const config = loadConfig();
    const server = new rpc.Server(config.rpcUrl);
    
    // We will simulate calling get_approved(160)
    const yldContract = new Contract(YLD_TOKEN);
    
    // Since get_approved is a view function, we can simulate it with a dummy account
    const dummyAccount = "GAQ44YTNFVMG2N3LFIUJA2AKQTXGSJBC3XNCMARQGHDFHD2TYZW6FIN3"; 
    // Wait, get_approved is a function. Let's see if we can read it.
    
    const builder = await server.getAccount(dummyAccount);
    // Actually just use server.simulateTransaction
    
    // Wait, let's just make a simple Node script
}

checkApproval();
