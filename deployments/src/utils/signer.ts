import { Keypair } from "@stellar/stellar-sdk";

export function loadKeypair(secret: string) {
    return Keypair.fromSecret(secret);
}
