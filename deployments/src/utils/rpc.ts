import { rpc } from "@stellar/stellar-sdk";

export function createRpc(rpcUrl: string) {
    return new rpc.Server(rpcUrl);
}
