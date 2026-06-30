import { Address, nativeToScVal, xdr } from "@stellar/stellar-sdk";
import { MultiContractDeployer } from "../deploy/multi-contract-deploy";
import { loadConfig } from "../../src/config/config";

const ALICE_SECRET = "SCTV3GL5KVKO7AOYDW42X3YTA36DVVL3VRSTUDSLTSHPO2KUHFNFFZGT";
const USDY = "CBAX3ONV37WHSEUM4TOM3CZOPHNYDZXYSOQNCMK2DJB4YG2WQFFBEFIV";
const BENJI = "CCWNM3F6256F6QMBGD5DQVKCI2DSA2PSNKGUWJPJ73GJX2FRMWGYIRHU";

async function main() {
    const config = loadConfig();
    const deployer = new MultiContractDeployer({
        network: config.network,
        deployerSecretKey: ALICE_SECRET,
        rpcUrl: config.rpcUrl
    });

    const aliceAddr = new Address("GBB3O2TXWCWKJ5PPORXY3BCIL6XIEMDVYJBQWWIWLY4BTHRQKOZDQ3WJ");

    try {
        const usdyBal = await deployer.readContract(USDY, "balance", [aliceAddr.toScVal()]);
        console.log("Alice USDY Balance:", usdyBal.toString());
    } catch (e) {
        console.log("USDY error", e);
    }

    try {
        const benjiBal = await deployer.readContract(BENJI, "balance", [aliceAddr.toScVal()]);
        console.log("Alice BENJI Balance:", benjiBal.toString());
    } catch (e) {
        console.log("BENJI error", e);
    }
}
main().catch(console.error);
