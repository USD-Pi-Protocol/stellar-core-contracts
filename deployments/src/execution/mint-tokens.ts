import { nativeToScVal } from "@stellar/stellar-sdk";
import { Command, Option } from "commander";
import { loadContext, requireDeployment } from "../utils/script-context";

// ============================================================================
// TYPES
// ============================================================================

export interface MintTokensOpts {
    contracts: string[];
    to: string;
    amount: number;
}

// ============================================================================
// MAIN
// ============================================================================

export async function main(opts: MintTokensOpts) {
    const { deployer, caller } = await loadContext();

    for (const tokenName of opts.contracts) {
        const tokenAddress = requireDeployment(deployer, tokenName);
        const decimals: number = Number(await deployer.readContract(tokenAddress, "decimals", []));
        const multiplier = BigInt(10) ** BigInt(decimals);
        const amountToMint = (BigInt(opts.amount) * multiplier).toString();

        console.log(`\n→ Minting ${opts.amount} (${amountToMint} base units) on ${tokenName}`);
        await deployer.invokeContract(tokenAddress, "mint", [
            nativeToScVal(caller, { type: "address" }),
            nativeToScVal(opts.to, { type: "address" }),
            nativeToScVal(amountToMint, { type: "u128" }),
        ]);
        console.log(`  ✅ Done.`);
    }
}

// ============================================================================
// STANDALONE
// ============================================================================

if (require.main === module) {
    const program = new Command();
    program
        .name("mint-tokens")
        .description("Mint tokens to an address (dev/testnet only)")
        .addOption(
            new Option("-c, --contracts <names...>", "Token contract name(s)")
                .argParser((v, prev: string[]) => (prev ?? []).concat(v))
                .makeOptionMandatory()
        )
        .addOption(new Option("-a, --to <address>", "Recipient address").makeOptionMandatory())
        .addOption(new Option("-m, --amount <amount>", "Whole-unit amount").makeOptionMandatory())
        .addHelpText(
            "after",
            `
Examples:
  NETWORK=testnet TAG=indexing1 bun run src/execution/mint-tokens.ts -c UsstToken -a GABCD... -m 1000`
        );

    program.parse(process.argv);
    const o = program.opts<{ contracts: string[]; to: string; amount: string }>();
    main({ ...o, amount: Number(o.amount) }).catch((err) => {
        console.error("Fatal error:", err);
        process.exit(1);
    });
}
