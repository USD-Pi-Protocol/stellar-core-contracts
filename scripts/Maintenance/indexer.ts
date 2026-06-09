import { rpc } from "@stellar/stellar-sdk";
import { loadConfig } from "./src/config";
import { Repository } from "./src/db";
import { discoverConfiguredContracts } from "./src/discovery";
import { indexEvents } from "./src/event-indexer";
import { log, logError } from "./src/log";

async function main() {
    const command = process.argv[2];
    if (!["backfill", "sync", "discover"].includes(command)) throw new Error("Usage: indexer <discover|backfill --from-ledger N|sync>");
    const config = loadConfig();
    const repo = new Repository(config.databaseUrl);
    try {
        await repo.migrate();
        log("contract_discovery_completed", { contracts: await discoverConfiguredContracts(config, repo, new rpc.Server(config.rpcUrl)) });
        if (command === "backfill") await indexEvents(config, repo, Number(argument("--from-ledger")), false);
        if (command === "sync") await indexEvents(config, repo, undefined, true);
    } finally { await repo.close(); }
}
function argument(name: string): string {
    const index = process.argv.indexOf(name);
    if (index < 0 || !process.argv[index + 1]) throw new Error(`${name} is required`);
    return process.argv[index + 1];
}
main().catch(error => { logError("event_indexer_failed", error); process.exitCode = 1; });
