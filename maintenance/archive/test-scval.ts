import { xdr } from "@stellar/stellar-sdk";

const val = xdr.ScVal.scvU32(12345);
const buf = val as any as Buffer; // incorrectly casting it to Buffer
try {
    const parsed = xdr.ScVal.fromXDR(buf);
} catch (e: any) {
    console.log("Error:", e.message);
}
