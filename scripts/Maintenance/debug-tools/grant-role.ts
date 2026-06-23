import { Keypair, Address, TransactionBuilder, Contract, nativeToScVal, Networks, rpc } from "@stellar/stellar-sdk";

const ALICE_SECRET = "SCTV3GL5KVKO7AOYDW42X3YTA36DVVL3VRSTUDSLTSHPO2KUHFNFFZGT";
const ALICE = Keypair.fromSecret(ALICE_SECRET);

const ISSUERS = [
    "CDL5YIKNICWRW4K7W3GNMQPB7VWNUVF2DZWI4G6NBGEA5RAVNDPAQ55G", // Issuer1
    "CAZZZLEEDC7VQFCMQOVG4OJV62WYKK2ACR2RNBE2T4KFYGHTCPT3RAY4", // Issuer2
    "CBM4SAH5XIRURCMYCKRIOANIYV2547OT323XGMOFTRHLBEQENFM27VHC", // Issuer3
    "CCLE5DBAXDB7T4VXACUWMM4HCM2ZWVBL55D7VM5STQCRA4B3CZEXCRXM", // Issuer4
];

async function main() {
    console.log("Granting YD_ROLE to Alice...");
    const server = new rpc.Server("https://soroban-testnet.stellar.org");
    const account = await server.getAccount(ALICE.publicKey());

    for (let i = 0; i < ISSUERS.length; i++) {
        const issuerId = ISSUERS[i];
        const issuer = new Contract(issuerId);

        const op = issuer.call(
            "grant_role",
            new Address(ALICE.publicKey()).toScVal(), // caller
            new Address(ALICE.publicKey()).toScVal(), // account
            nativeToScVal("YD_ROLE", { type: "string" }) // role
        );

        let tx = new TransactionBuilder(account, { fee: "100000", networkPassphrase: Networks.TESTNET })
            .addOperation(op)
            .setTimeout(30)
            .build();
            
        tx = await server.prepareTransaction(tx);
        tx.sign(ALICE);

        try {
            const sent = await server.sendTransaction(tx);
            console.log(`[Issuer ${i+1}] Sent transaction: ${sent.hash}`);
            
            // Wait for confirmation
            for (let attempt = 0; attempt < 10; attempt++) {
                await new Promise(r => setTimeout(r, 2000));
                const res = await server.getTransaction(sent.hash);
                if (res.status === "SUCCESS") {
                    console.log(`[Issuer ${i+1}] YD_ROLE granted successfully!`);
                    break;
                } else if (res.status === "FAILED") {
                    console.error(`[Issuer ${i+1}] FAILED on-chain:`, res.resultXdr);
                    break;
                }
            }
        } catch (e: any) {
            console.error(`[Issuer ${i+1}] Simulation/Submission failed:`, e.message);
        }
    }
}

main().catch(console.error);
