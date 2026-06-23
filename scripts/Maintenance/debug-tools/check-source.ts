import { Keypair } from "@stellar/stellar-sdk";

const s = "SCUTH6FW77HF3YKRU77UBN3DS7UDQMJTGUKNIAAXVQ6LOXE5HYECDVKI";
console.log(Keypair.fromSecret(s).publicKey());
