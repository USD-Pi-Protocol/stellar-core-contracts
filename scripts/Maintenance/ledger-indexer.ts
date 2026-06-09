import { rpc } from "@stellar/stellar-sdk";
import { loadConfig } from "./src/config";
import { Repository } from "./src/db";
import { discoverConfiguredContracts } from "./src/discovery";
import { importSnapshot, ingestLedgers } from "./src/authoritative-indexer";
import { log, logError } from "./src/log";

async function main() {
    const command = process.argv[2];
    const networkIndex = process.argv.indexOf("--network");
    const config = loadConfig(networkIndex >= 0 ? process.argv[networkIndex + 1] : undefined);
    const repo = new Repository(config.databaseUrl);
    try {
        await repo.migrate();
        if (command === "import-snapshot") log("snapshot_import_completed", { importedKeys: await importSnapshot(config, repo) });
        else if (command === "resolve-deployments") log("contract_discovery_completed", { contracts: await discoverConfiguredContracts(config, repo, new rpc.Server(config.rpcUrl)) });
        else if (command === "backfill") await ingestLedgers(config, repo, optionalNumber("--from-ledger"), false);
        else if (command === "sync") await ingestLedgers(config, repo, undefined, true);
        else if (command === "coverage") log("coverage", await repo.coverage(config.network));
        else throw new Error("Usage: ledger-indexer <import-snapshot|resolve-deployments|backfill|sync|coverage> [--from-ledger N] [--network NETWORK]");
    } finally { await repo.close(); }
}
function optionalNumber(name: string): number | undefined {
    const index = process.argv.indexOf(name);
    return index >= 0 && process.argv[index + 1] ? Number(process.argv[index + 1]) : undefined;
}
main().catch(error => { logError("ledger_indexer_failed", error); process.exitCode = 1; });
