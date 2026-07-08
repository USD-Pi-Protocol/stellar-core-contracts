import { nativeToScVal } from "@stellar/stellar-sdk";
import { Command, Option } from "commander";
import { loadContext, requireDeployment } from "../utils/script-context";

// ============================================================================
// TYPES
// ============================================================================

export interface HasRoleOpts {
    contracts: string[];
    roles: string[];
    account?: string;
}

// ============================================================================
// MAIN
// ============================================================================

export async function main(opts: HasRoleOpts) {
    const { deployer, caller } = await loadContext();
    const account = opts.account ?? caller;

    console.log(`\n🔍 Checking roles for ${account}\n`);

    for (const contractName of opts.contracts) {
        const contractAddress = requireDeployment(deployer, contractName);
        console.log(`Contract: ${contractName} (${contractAddress})`);
        for (const role of opts.roles) {
            const hasRole: boolean = await deployer.readContract(contractAddress, "has_role", [
                nativeToScVal(account, { type: "address" }),
                nativeToScVal(role, { type: "string" }),
            ]);
            console.log(`  ${hasRole ? "✅  HAS" : "❌  MISSING"}  ${role}`);
        }
        console.log();
    }
}

// ============================================================================
// STANDALONE
// ============================================================================

if (require.main === module) {
    const program = new Command();
    program
        .name("has-role")
        .description("Check whether an address holds a role on one or more contracts")
        .addOption(
            new Option("-c, --contracts <names...>", "Contract name(s) from deployments file")
                .argParser((val, prev: string[]) => (prev ?? []).concat(val))
                .makeOptionMandatory()
        )
        .addOption(
            new Option("-r, --roles <roles...>", "Role name(s) to check")
                .argParser((val, prev: string[]) => (prev ?? []).concat(val))
                .makeOptionMandatory()
        )
        .addOption(new Option("-a, --account <address>", "Address to check (defaults to caller)"))
        .addHelpText(
            "after",
            `
Examples:
  NETWORK=mainnet TAG=mainnet bun run src/access-control/has-role.ts -c CoreContract -r DEFAULT_ADMIN_ROLE MINTER_ROLE`
        );

    program.parse(process.argv);
    const o = program.opts<HasRoleOpts>();
    main(o).catch((err) => {
        console.error("Fatal error:", err);
        process.exit(1);
    });
}
