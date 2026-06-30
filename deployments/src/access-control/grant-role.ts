import { Keypair, nativeToScVal, xdr } from "@stellar/stellar-sdk";
import dotenv from "dotenv";
import { MultiContractDeployer } from "../deploy/multi-contract-deploy";
import { DeploymentConfig } from "../deploy/contracts.configs";
import { Command, Option } from "commander";

// ============================================================================
// CLI DEFINITION
// ============================================================================

const program = new Command();

program
    .name("grant-role")
    .description("Grant a role on one or more Soroban contracts")
    .version("1.0.0")

    .addOption(
        new Option("-c, --contracts <names...>", "One or more contract names to call grant_role on")
            .argParser((val, prev: string[]) => (prev ?? []).concat(val))
            .makeOptionMandatory()
    )

    .addOption(
        new Option(
            "-r, --role <role>",
            "Role to grant  e.g. REGISTER_ROLE, MINTER_ROLE, PAUSER_ROLE"
        ).makeOptionMandatory()
    )

    .addOption(
        new Option(
            "-a, --receiver <address>",
            "Stellar address that will receive the role  (defaults to deployer address)"
        )
    )

    .addHelpText(
        "after",
        `
Examples:
  # Grant REGISTER_ROLE on one contract to deployer (default receiver)
  npx ts-node grant-role.ts -c RegisterContract -r REGISTER_ROLE
 
  # Grant MINTER_ROLE on multiple contracts to a specific address
  npx ts-node grant-role.ts \\
    -c USDTContract USDYContract \\
    -r MINTER_ROLE \\
    -a GABCD...XYZ
 
  # Override network via env
  NETWORK=mainnet npx ts-node grant-role.ts -c RegisterContract -r PAUSER_ROLE
`
    );
// ============================================================================
// MAIN Access Control -- SCRIPT
// ============================================================================

async function main() {
    dotenv.config();

    program.parse(process.argv);

    const opts = program.opts<{
        contracts: string[];
        role:      string;
        receiver?: string;
    }>();

    const network: string = process.env.NETWORK || "";
    if (network != "testnet" && network != "mainnet") {
        console.error("❌  NETWORK env must be 'testnet' or 'mainnet'");
        process.exit(1);
    }

    const tag: string = process.env.TAG || "testing";
    // Configuration
    const config: DeploymentConfig = {
        network: network,
        deployerSecretKey: process.env.SOURCE_SECRET || "YOUR_SECRET_KEY",
        tag: tag,
        deploymentsFilePath: process.env.DEPLOYMENT_FILE_PATH || "./deployments.json",
    };

    if (config.deployerSecretKey === "YOUR_SECRET_KEY") {
        console.error("❌  SOURCE_SECRET env variable is not set");
        process.exit(1);
    }

    // Initialize deployer
    const deployer = new MultiContractDeployer(config);
    await deployer.init();
    const deployerAddress = deployer.getPublicAddress();

    // Receiver defaults to deployer if not provided
    const receiver = opts.receiver ?? deployerAddress;

    // ── Confirmation prompt ────────────────────────────────────────────────
    console.log("\n⚠️   Grant Role — Summary");
    console.log("─".repeat(52));
    console.log(`  Caller    : ${deployerAddress}`);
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
        let isPresent = deployer.deploymentManager.getDeployment(
            deployer.tag,
            deployer.network,
            contractName
        );
        if (isPresent === null) {
            console.error(
                `❌  Deployment not found for "${contractName}". Check your deployments file.`
            );
            process.exit(1);
        }
        let contractAddress: string = isPresent?.address;

        await deployer.invokeContract(contractAddress, "grant_role", [
            nativeToScVal(deployerAddress, { type: "address" }),
            nativeToScVal(receiver, { type: "address" }),
            nativeToScVal(opts.role, { type: "string" }),
        ]);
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
