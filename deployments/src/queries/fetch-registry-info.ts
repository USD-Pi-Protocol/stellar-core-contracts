import { nativeToScVal } from "@stellar/stellar-sdk";
import { loadReadonlyContext, requireDeployment } from "../utils/script-context";

// ============================================================================
// MAIN
// ============================================================================

export async function main() {
    const { deployer } = await loadReadonlyContext();

    const registerAddress = requireDeployment(deployer, "RegisterContract");

    console.log("\n" + "=".repeat(80));
    console.log("Registry Contract Information");
    console.log("=".repeat(80));

    const assetCounter: number = await deployer.readContract(registerAddress, "fetch_counter", []);
    const yld: string = await deployer.readContract(registerAddress, "fetch_yld_token", []);
    const usst: string = await deployer.readContract(registerAddress, "fetch_usst_token", []);
    const core: string = await deployer.readContract(registerAddress, "fetch_core", []);
    const treasury: string = await deployer.readContract(registerAddress, "fetch_treasury", []);
    const version: string = await deployer.readContract(
        registerAddress,
        "get_contract_version",
        []
    );

    console.log(`  Register    : ${registerAddress}`);
    console.log(`  USST        : ${usst}`);
    console.log(`  YLD         : ${yld}`);
    console.log(`  Core        : ${core}`);
    console.log(`  Treasury    : ${treasury}`);
    console.log(`  Version     : ${version}`);
    console.log(`  Asset count : ${assetCounter}`);

    for (let i = 1; i <= assetCounter; i++) {
        const data = await deployer.readContract(registerAddress, "fetch_asset_data", [
            nativeToScVal(i, { type: "u64" }),
        ]);
        console.log(`\n  Asset [${i}]:`);
        const replacer = (_: string, v: unknown) => (typeof v === "bigint" ? v.toString() : v);
        console.log("  " + JSON.stringify(data, replacer, 2).replace(/\n/g, "\n  "));
    }

    console.log("\n" + "=".repeat(80) + "\n");
}

// ============================================================================
// STANDALONE
// ============================================================================

if (require.main === module) {
    const { Command } = require("commander");
    const program = new Command();
    program
        .name("registry-info")
        .description(
            "Print RegisterContract state: tokens, treasury, version, and all registered assets"
        )
        .addHelpText(
            "after",
            `
Notes:
  No SOURCE_SECRET required — reads public on-chain data via simulation.
  Optionally set SOURCE_ACCOUNT to use a specific public key for the RPC call.

Env:
  NETWORK, TAG, DEPLOYMENT_FILE_PATH
  SOURCE_ACCOUNT (optional)

Examples:
  NETWORK=mainnet TAG=mainnet bun run src/queries/fetch-registry-info.ts`
        );
    program.parse(process.argv);
    main().catch((err) => {
        console.error("Fatal error:", err);
        process.exit(1);
    });
}
