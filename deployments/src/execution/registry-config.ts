import { nativeToScVal, xdr } from "@stellar/stellar-sdk";
import { Command, Option } from "commander";
import { loadContext, requireDeployment, requireEnvInt } from "../utils/script-context";
import type { MultiContractDeployer } from "../deploy/multi-contract-deploy";

// ============================================================================
// TYPES
// ============================================================================

export interface SetCutOpts {
    assetId: number;
    cut: string;
}
export interface SetLimitsOpts {
    assetId: number;
    limit: string;
    minDeposit: string;
}
export interface SetFeesOpts {
    assetId: number;
    depositFee: string;
    withdrawFee: string;
    yieldFee: string;
    insuranceFee: string;
}
export interface SetDurationsOpts {
    assetId: number;
    duration: string;
    yieldDuration: string;
}
export interface SetBufferOpts {
    assetId: number;
    buffer: string;
}
export interface SetOracleOpts {
    assetId: number;
    oracle: string;
}
export interface FetchAssetOpts {
    assetId: number;
}

// ============================================================================
// ACTIONS
// ============================================================================

async function confirmOrExit(deployer: MultiContractDeployer, msg: string) {
    const ok = await deployer.deploymentManager.promptConfirmation(msg);
    if (!ok) {
        console.log("❌  Cancelled.\n");
        process.exit(0);
    }
}

export async function setCut(opts: SetCutOpts) {
    const { deployer, caller, network, tag } = await loadContext();
    const registerAddress = requireDeployment(deployer, "RegisterContract");

    console.log("\n⚠️   Set Haircut — Summary");
    console.log("─".repeat(52));
    console.log(`  Register  : ${registerAddress}`);
    console.log(`  Asset ID  : ${opts.assetId}`);
    console.log(`  Cut       : ${opts.cut}`);
    console.log(`  Caller    : ${caller}`);
    console.log(`  Network   : ${network}  |  Tag : ${tag}`);
    console.log("─".repeat(52));

    await confirmOrExit(deployer, "Confirm set_cut on RegisterContract?");

    await deployer.invokeContract(registerAddress, "set_cut", [
        nativeToScVal(caller, { type: "address" }),
        nativeToScVal(opts.assetId, { type: "u64" }),
        nativeToScVal(opts.cut, { type: "u128" }),
    ]);
    console.log(`✅  Haircut updated to ${opts.cut} for asset ${opts.assetId}.\n`);
}

export async function setLimits(opts: SetLimitsOpts) {
    const { deployer, caller, network, tag } = await loadContext();
    const registerAddress = requireDeployment(deployer, "RegisterContract");

    console.log("\n⚠️   Set Limits — Summary");
    console.log("─".repeat(52));
    console.log(`  Register    : ${registerAddress}`);
    console.log(`  Asset ID    : ${opts.assetId}`);
    console.log(`  Limit       : ${opts.limit}`);
    console.log(`  Min deposit : ${opts.minDeposit}`);
    console.log(`  Caller      : ${caller}`);
    console.log(`  Network     : ${network}  |  Tag : ${tag}`);
    console.log("─".repeat(52));

    await confirmOrExit(deployer, "Confirm set_limits on RegisterContract?");

    await deployer.invokeContract(registerAddress, "set_limits", [
        nativeToScVal(caller, { type: "address" }),
        nativeToScVal(opts.assetId, { type: "u64" }),
        nativeToScVal(opts.limit, { type: "u128" }),
        nativeToScVal(opts.minDeposit, { type: "u128" }),
    ]);
    console.log(`✅  Limits updated for asset ${opts.assetId}.\n`);
}

export async function setFees(opts: SetFeesOpts) {
    const { deployer, caller, network, tag } = await loadContext();
    const registerAddress = requireDeployment(deployer, "RegisterContract");

    console.log("\n⚠️   Set Fees — Summary");
    console.log("─".repeat(52));
    console.log(`  Register      : ${registerAddress}`);
    console.log(`  Asset ID      : ${opts.assetId}`);
    console.log(`  Deposit fee   : ${opts.depositFee}`);
    console.log(`  Withdraw fee  : ${opts.withdrawFee}`);
    console.log(`  Yield fee     : ${opts.yieldFee}`);
    console.log(`  Insurance fee : ${opts.insuranceFee}`);
    console.log(`  Caller        : ${caller}`);
    console.log(`  Network       : ${network}  |  Tag : ${tag}`);
    console.log("─".repeat(52));

    await confirmOrExit(deployer, "Confirm set_fees on RegisterContract?");

    await deployer.invokeContract(registerAddress, "set_fees", [
        nativeToScVal(caller, { type: "address" }),
        nativeToScVal(opts.assetId, { type: "u64" }),
        nativeToScVal(opts.depositFee, { type: "u128" }),
        nativeToScVal(opts.withdrawFee, { type: "u128" }),
        nativeToScVal(opts.yieldFee, { type: "u128" }),
        nativeToScVal(opts.insuranceFee, { type: "u128" }),
    ]);
    console.log(`✅  Fees updated for asset ${opts.assetId}.\n`);
}

export async function setDurations(opts: SetDurationsOpts) {
    const { deployer, caller, network, tag } = await loadContext();
    const registerAddress = requireDeployment(deployer, "RegisterContract");

    console.log("\n⚠️   Set Durations — Summary");
    console.log("─".repeat(52));
    console.log(`  Register       : ${registerAddress}`);
    console.log(`  Asset ID       : ${opts.assetId}`);
    console.log(`  Duration       : ${opts.duration}s`);
    console.log(`  Yield duration : ${opts.yieldDuration}s`);
    console.log(`  Caller         : ${caller}`);
    console.log(`  Network        : ${network}  |  Tag : ${tag}`);
    console.log("─".repeat(52));

    await confirmOrExit(deployer, "Confirm set_durations on RegisterContract?");

    await deployer.invokeContract(registerAddress, "set_durations", [
        nativeToScVal(caller, { type: "address" }),
        nativeToScVal(opts.assetId, { type: "u64" }),
        nativeToScVal(opts.duration, { type: "u64" }),
        nativeToScVal(opts.yieldDuration, { type: "u64" }),
    ]);
    console.log(`✅  Durations updated for asset ${opts.assetId}.\n`);
}

export async function setBuffer(opts: SetBufferOpts) {
    const { deployer, caller, network, tag } = await loadContext();
    const registerAddress = requireDeployment(deployer, "RegisterContract");

    console.log("\n⚠️   Set Additional Buffer — Summary");
    console.log("─".repeat(52));
    console.log(`  Register : ${registerAddress}`);
    console.log(`  Asset ID : ${opts.assetId}`);
    console.log(`  Buffer   : ${opts.buffer || "(empty)"}`);
    console.log(`  Caller   : ${caller}`);
    console.log(`  Network  : ${network}  |  Tag : ${tag}`);
    console.log("─".repeat(52));

    await confirmOrExit(deployer, "Confirm set_additional_buffer on RegisterContract?");

    await deployer.invokeContract(registerAddress, "set_additional_buffer", [
        nativeToScVal(caller, { type: "address" }),
        nativeToScVal(opts.assetId, { type: "u64" }),
        nativeToScVal(Buffer.from(opts.buffer), { type: "bytes" }),
    ]);
    console.log(`✅  Additional buffer updated for asset ${opts.assetId}.\n`);
}

export async function setOracle(opts: SetOracleOpts) {
    const { deployer, caller, network, tag } = await loadContext();
    const registerAddress = requireDeployment(deployer, "RegisterContract");

    console.log("\n⚠️   Set Oracle — Summary");
    console.log("─".repeat(52));
    console.log(`  Register : ${registerAddress}`);
    console.log(`  Asset ID : ${opts.assetId}`);
    console.log(`  Oracle   : ${opts.oracle}`);
    console.log(`  Caller   : ${caller}`);
    console.log(`  Network  : ${network}  |  Tag : ${tag}`);
    console.log("─".repeat(52));

    await confirmOrExit(deployer, "Confirm set_oracle on RegisterContract?");

    await deployer.invokeContract(registerAddress, "set_oracle", [
        nativeToScVal(caller, { type: "address" }),
        nativeToScVal(opts.assetId, { type: "u64" }),
        nativeToScVal(opts.oracle, { type: "address" }),
    ]);
    console.log(`✅  Oracle updated to ${opts.oracle} for asset ${opts.assetId}.\n`);
}

export async function fetchAssetData(opts: FetchAssetOpts) {
    const { deployer } = await loadContext();
    const registerAddress = requireDeployment(deployer, "RegisterContract");

    const data = await deployer.readContract(registerAddress, "fetch_asset_data", [
        nativeToScVal(opts.assetId, { type: "u64" }),
    ]);
    const replacer = (_: string, v: unknown) => (typeof v === "bigint" ? v.toString() : v);
    console.log(JSON.stringify(data, replacer, 2));
}

// ============================================================================
// STANDALONE
// ============================================================================

if (require.main === module) {
    const program = new Command();
    program
        .name("registry-config")
        .description("Configure a registered asset in the Register contract")
        .addHelpText(
            "after",
            `
Commands:
  set-cut       Update haircut for an asset
  set-limits    Update deposit limit and minimum deposit
  set-fees      Update deposit, withdraw, yield, and insurance fees
  set-durations Update lock duration and yield duration
  set-buffer    Update the additional buffer bytes for an asset
  set-oracle    Point an asset at a new oracle address
  fetch         Read and print current asset data

Run a subcommand with --help for its specific flags.

Env (all subcommands):
  SOURCE_SECRET, NETWORK, TAG, DEPLOYMENT_FILE_PATH`
        );

    // set-cut
    program
        .command("set-cut")
        .description("Update haircut for an asset  —  set_cut(caller, id, cut)")
        .addOption(new Option("-i, --asset-id <id>", "Numeric asset ID").makeOptionMandatory())
        .addOption(new Option("-c, --cut <amount>", "Haircut value (u128)").makeOptionMandatory())
        .addHelpText(
            "after",
            `
Notes:
  Requires REGISTER_ROLE on the caller.
  Cut is expressed in token base units (u128).

Examples:
  NETWORK=mainnet TAG=mainnet bun run src/execution/registry-config.ts set-cut -i 1 -c 10000000`
        )
        .action(async (opts) => {
            await setCut({ assetId: Number(opts.assetId), cut: opts.cut });
        });

    // set-limits
    program
        .command("set-limits")
        .description("Update deposit limit and minimum deposit for an asset")
        .addOption(new Option("-i, --asset-id <id>", "Numeric asset ID").makeOptionMandatory())
        .addOption(
            new Option("-l, --limit <amount>", "Max total deposit cap (u128)").makeOptionMandatory()
        )
        .addOption(
            new Option(
                "-m, --min-deposit <amount>",
                "Minimum deposit amount (u128)"
            ).makeOptionMandatory()
        )
        .addHelpText(
            "after",
            `
Notes:
  Requires REGISTER_ROLE on the caller.

Examples:
  NETWORK=mainnet TAG=mainnet bun run src/execution/registry-config.ts set-limits -i 1 -l 6000000000000 -m 1000000`
        )
        .action(async (opts) => {
            await setLimits({
                assetId: Number(opts.assetId),
                limit: opts.limit,
                minDeposit: opts.minDeposit,
            });
        });

    // set-fees
    program
        .command("set-fees")
        .description("Update deposit, withdraw, yield, and insurance fees for an asset")
        .addOption(new Option("-i, --asset-id <id>", "Numeric asset ID").makeOptionMandatory())
        .addOption(new Option("--deposit-fee <amount>", "Deposit fee (u128)").makeOptionMandatory())
        .addOption(
            new Option("--withdraw-fee <amount>", "Withdraw fee (u128)").makeOptionMandatory()
        )
        .addOption(new Option("--yield-fee <amount>", "Yield fee (u128)").makeOptionMandatory())
        .addOption(
            new Option("--insurance-fee <amount>", "Insurance fee (u128)").makeOptionMandatory()
        )
        .addHelpText(
            "after",
            `
Notes:
  Requires REGISTER_ROLE on the caller.
  All fee values are in token base units (u128).

Examples:
  NETWORK=mainnet TAG=mainnet bun run src/execution/registry-config.ts set-fees \\
    -i 1 --deposit-fee 1000000 --withdraw-fee 1000000 --yield-fee 100000000 --insurance-fee 1000000`
        )
        .action(async (opts) => {
            await setFees({
                assetId: Number(opts.assetId),
                depositFee: opts.depositFee,
                withdrawFee: opts.withdrawFee,
                yieldFee: opts.yieldFee,
                insuranceFee: opts.insuranceFee,
            });
        });

    // set-durations
    program
        .command("set-durations")
        .description("Update lock duration and yield duration for an asset")
        .addOption(new Option("-i, --asset-id <id>", "Numeric asset ID").makeOptionMandatory())
        .addOption(
            new Option(
                "-d, --duration <seconds>",
                "Asset lock duration in seconds (u64)"
            ).makeOptionMandatory()
        )
        .addOption(
            new Option(
                "-y, --yield-duration <seconds>",
                "Minimum hold before yield claim in seconds (u64)"
            ).makeOptionMandatory()
        )
        .addHelpText(
            "after",
            `
Notes:
  Requires REGISTER_ROLE on the caller.

Examples:
  NETWORK=mainnet TAG=mainnet bun run src/execution/registry-config.ts set-durations -i 1 -d 31104000 -y 2592000`
        )
        .action(async (opts) => {
            await setDurations({
                assetId: Number(opts.assetId),
                duration: opts.duration,
                yieldDuration: opts.yieldDuration,
            });
        });

    // set-buffer
    program
        .command("set-buffer")
        .description("Update the additional buffer bytes stored for an asset")
        .addOption(new Option("-i, --asset-id <id>", "Numeric asset ID").makeOptionMandatory())
        .addOption(
            new Option(
                "-b, --buffer <hex>",
                "Buffer content as a UTF-8 string (use empty string to clear)"
            ).default("")
        )
        .addHelpText(
            "after",
            `
Notes:
  Requires REGISTER_ROLE on the caller.

Examples:
  NETWORK=mainnet TAG=mainnet bun run src/execution/registry-config.ts set-buffer -i 1 -b ""`
        )
        .action(async (opts) => {
            await setBuffer({ assetId: Number(opts.assetId), buffer: opts.buffer });
        });

    // set-oracle
    program
        .command("set-oracle")
        .description("Point an asset at a new oracle contract address")
        .addOption(new Option("-i, --asset-id <id>", "Numeric asset ID").makeOptionMandatory())
        .addOption(
            new Option(
                "-o, --oracle <address>",
                "New oracle contract address"
            ).makeOptionMandatory()
        )
        .addHelpText(
            "after",
            `
Notes:
  Requires REGISTER_ROLE on the caller.

Examples:
  NETWORK=mainnet TAG=mainnet bun run src/execution/registry-config.ts set-oracle -i 1 -o CA2M...`
        )
        .action(async (opts) => {
            await setOracle({ assetId: Number(opts.assetId), oracle: opts.oracle });
        });

    // fetch
    program
        .command("fetch")
        .description("Read and print current asset data from the Register")
        .addOption(new Option("-i, --asset-id <id>", "Numeric asset ID").makeOptionMandatory())
        .addHelpText(
            "after",
            `
Notes:
  No SOURCE_SECRET required — reads public on-chain data.

Examples:
  NETWORK=mainnet TAG=mainnet bun run src/execution/registry-config.ts fetch -i 1`
        )
        .action(async (opts) => {
            await fetchAssetData({ assetId: Number(opts.assetId) });
        });

    program.parse(process.argv);
}
