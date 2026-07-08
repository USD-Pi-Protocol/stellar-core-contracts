import { nativeToScVal } from "@stellar/stellar-sdk";
import { Command, Option } from "commander";
import { loadContext, requireDeployment } from "../utils/script-context";

// ============================================================================
// TYPES
// ============================================================================

export interface RevokeRoleOpts {
    contracts: string[];
    role: string;
    receiver: string;
}

// ============================================================================
// MAIN
// ============================================================================

export async function main(opts: RevokeRoleOpts) {
    const { deployer, caller, network, tag } = await loadContext();

    console.log("\n⚠️   Revoke Role — Summary");
    console.log("─".repeat(52));
    console.log(`  Caller    : ${caller}`);
    console.log(`  Contracts : ${opts.contracts.join(", ")}`);
    console.log(`  Role      : ${opts.role}`);
    console.log(`  Receiver  : ${opts.receiver}`);
    console.log(`  Tag       : ${tag}`);
    console.log(`  Network   : ${network}`);
    console.log("─".repeat(52));

    const confirmed = await deployer.deploymentManager.promptConfirmation(
        "Do you want to continue?"
    );
    if (!confirmed) {
        console.log("❌  RevokeRole cancelled.\n");
        return;
    }

    for (const contractName of opts.contracts) {
        const contractAddress = requireDeployment(deployer, contractName);
        await deployer.invokeContract(contractAddress, "revoke_role", [
            nativeToScVal(caller, { type: "address" }),
            nativeToScVal(opts.receiver, { type: "address" }),
            nativeToScVal(opts.role, { type: "string" }),
        ]);
        console.log(`  ✅ Revoked ${opts.role} on ${contractName} from ${opts.receiver}`);
    }
}

// ============================================================================
// STANDALONE
// ============================================================================

if (require.main === module) {
    const program = new Command();
    program
        .name("revoke-role")
        .description("Revoke a role from an address on one or more contracts")
        .addOption(
            new Option("-c, --contracts <names...>", "Contract name(s) from deployments file")
                .argParser((val, prev: string[]) => (prev ?? []).concat(val))
                .makeOptionMandatory()
        )
        .addOption(
            new Option("-r, --role <role>", "Role to revoke e.g. MINTER_ROLE").makeOptionMandatory()
        )
        .addOption(
            new Option(
                "-a, --receiver <address>",
                "Address to revoke the role from"
            ).makeOptionMandatory()
        )
        .addHelpText(
            "after",
            `
Examples:
  NETWORK=mainnet TAG=mainnet bun run src/access-control/revoke-role.ts -c UsstToken -r MINTER_ROLE -a GABCD...`
        );

    program.parse(process.argv);
    const o = program.opts<RevokeRoleOpts>();
    main(o).catch((err) => {
        console.error("Fatal error:", err);
        process.exit(1);
    });
}
