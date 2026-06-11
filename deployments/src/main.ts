import { Keypair, nativeToScVal, xdr } from "@stellar/stellar-sdk";
import dotenv from "dotenv";
import { deposit } from "./execution/deposit";
// ============================================================================
// MAIN Execution / Looping of another SCRIPTs
// ============================================================================

async function main() {
    dotenv.config();

    for (let index = 0; index < 1000; index++) {
        await deposit("1");
    }
}

// ============================================================================
// RUN
// ============================================================================

if (require.main === module) {
    main().catch((error) => {
        console.error("Fatal error:", error);
        process.exit(1);
    });
}
