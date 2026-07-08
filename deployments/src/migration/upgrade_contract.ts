import path from "path";
import { Command, Option } from "commander";
import { loadContext, requireDeployment } from "../utils/script-context";
import { ContractConfig } from "../deploy/contracts.configs";

// ============================================================================
// TYPES
// ============================================================================

export interface UpgradeContractOpts {
    contract: string;
    wasmFile: string;
    basePath: string;
}

// ============================================================================
// MAIN
// ============================================================================

export async function main(opts: UpgradeContractOpts) {
    const { deployer, network, tag } = await loadContext();

    // Verify the contract exists before paying for an upload
    requireDeployment(deployer, opts.contract);

    console.log(`\n🔄 Upgrade Contract — Network: ${network}  |  Tag: ${tag}`);
    console.log(`   Contract : ${opts.contract}`);
    console.log(`   Wasm     : ${path.join(opts.basePath, opts.wasmFile)}\n`);

    const contractConfig: ContractConfig = {
        name: opts.contract,
        wasmPath: path.join(opts.basePath, opts.wasmFile),
        initArgs: [],
    };

    await deployer.upgradeContractInstance(contractConfig, true);
    console.log(`\n✅ ${opts.contract} upgraded successfully.\n`);
}

// ============================================================================
// STANDALONE
// ============================================================================

if (require.main === module) {
    const program = new Command();
    program
        .name("upgrade-contract")
        .description("Upgrade an existing contract instance to a new wasm")
        .addOption(
            new Option(
                "-b, --base-path <path>",
                "Directory with compiled .wasm files"
            ).makeOptionMandatory()
        )
        .addOption(
            new Option(
                "-c, --contract <name>",
                "Contract name from deployments file"
            ).makeOptionMandatory()
        )
        .addOption(
            new Option(
                "-w, --wasm-file <filename>",
                "Wasm filename e.g. register.wasm"
            ).makeOptionMandatory()
        )
        .addHelpText(
            "after",
            `
Examples:
  NETWORK=mainnet TAG=mainnet bun run src/migration/upgrade_contract.ts -b ./target/wasm32 -c RegisterContract -w register.wasm`
        );

    program.parse(process.argv);
    const o = program.opts<UpgradeContractOpts>();
    main(o).catch((err) => {
        console.error("Fatal error:", err);
        process.exit(1);
    });
}
