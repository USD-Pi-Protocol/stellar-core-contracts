import { xdr, scValToNative } from "@stellar/stellar-sdk";

const val = xdr.ScVal.scvU32(12345);
const buf = val.toXDR();
const parsed = xdr.ScVal.fromXDR(buf);
console.log(scValToNative(parsed));
