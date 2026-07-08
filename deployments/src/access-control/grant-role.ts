import { nativeToScVal } from "@stellar/stellar-sdk";
import { Command, Option } from "commander";
import { loadContext, requireDeployment } from "../utils/script-context";

// ============================================================================
// TYPES
// ============================================================================

export interface GrantRoleOpts {
    contracts: string[];
    role: string;
    receiver?: string;
}

// ============================================================================
// MAIN
// ============================================================================

export async function main(opts: GrantRoleOpts) {
    const { deployer, caller, network, tag } = await loadContext();
    const receiver = opts.receiver ?? caller;

    console.log("\n⚠️   Grant Role — Summary");
    console.log("─".repeat(52));
    console.log(`  Caller    : ${caller}`);
    console.log(`  Contracts : ${opts.contracts.join(", ")}`);
    console.log(`  Role      : ${opts.role}`);
    console.log(`  Receiver  : ${receiver}`);
    console.log(`  Tag       : ${tag}`);
    console.log(`  Network   : ${network}`);
    console.log("─".repeat(52));

    const confirmed = await deployer.deploymentManager.promptConfirmation(
        "Do you want to continue?"
    );
    if (!confirmed) {
        console.log("❌  GrantRole cancelled.\n");
        return;
    }

    for (const contractName of opts.contracts) {
        const contractAddress = requireDeployment(deployer, contractName);
        await deployer.invokeContract(contractAddress, "grant_role", [
            nativeToScVal(caller, { type: "address" }),
            nativeToScVal(receiver, { type: "address" }),
            nativeToScVal(opts.role, { type: "string" }),
        ]);
        console.log(`  ✅ Granted ${opts.role} on ${contractName}`);
    }
}

// ============================================================================
// STANDALONE
// ============================================================================

if (require.main === module) {
    const program = new Command();
    program
        .name("grant-role")
        .description("Grant a role on one or more Soroban contracts")
        .addOption(
            new Option("-c, --contracts <names...>", "Contract name(s) from deployments file")
                .argParser((val, prev: string[]) => (prev ?? []).concat(val))
                .makeOptionMandatory()
        )
        .addOption(
            new Option("-r, --role <role>", "Role to grant e.g. MINTER_ROLE").makeOptionMandatory()
        )
        .addOption(
            new Option(
                "-a, --receiver <address>",
                "Address to receive the role (defaults to caller)"
            )
        )
        .addHelpText(
            "after",
            `
Examples:
  NETWORK=mainnet TAG=mainnet bun run src/access-control/grant-role.ts -c RegisterContract -r REGISTER_ROLE
  NETWORK=testnet  TAG=indexing1 bun run src/access-control/grant-role.ts -c UsstToken YldToken -r MINTER_ROLE -a GABCD...`
        );

    program.parse(process.argv);
    const o = program.opts<GrantRoleOpts>();
    main(o).catch((err) => {
        console.error("Fatal error:", err);
        process.exit(1);
    });
}
