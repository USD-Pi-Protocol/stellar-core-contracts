import { rpc } from "@stellar/stellar-sdk";
import { loadConfig } from "../config/config";
import { Repository } from "../db/db";
import { discoverConfiguredContracts } from "../utils/discovery";
import { indexEvents } from "./event-indexer";
import { log, logError } from "../utils/log";

async function main() {
	const command = process.argv[2];
	if (!["backfill", "sync", "discover"].includes(command))
		throw new Error(
			"Usage: indexer <discover|backfill --from-ledger N|sync>",
		);
	const config = loadConfig();
	const repo = new Repository(config.databaseUrl);
	try {
		await repo.migrate();
		log("contract_discovery_completed", {
			contracts: await retryDiscovery(config, repo),
		});
		if (command === "backfill")
			await indexEvents(
				config,
				repo,
				Number(argument("--from-ledger")),
				false,
			);
		if (command === "sync")
			await indexEvents(config, repo, undefined, true);
	} finally {
		await repo.close();
	}
}

async function retryDiscovery(
	config: ReturnType<typeof loadConfig>,
	repo: Repository,
): Promise<number> {
	for (let attempt = 1; ; attempt++) {
		try {
			return await discoverConfiguredContracts(
				config,
				repo,
				new rpc.Server(config.rpcUrl),
			);
		} catch (error) {
			if (attempt >= 5) throw error;
			log("contract_discovery_retrying", {
				attempt,
				error: error instanceof Error ? error.message : String(error),
			});
			await new Promise((resolve) => setTimeout(resolve, attempt * 2000));
		}
	}
}
function argument(name: string): string {
	const index = process.argv.indexOf(name);
	if (index < 0 || !process.argv[index + 1])
		throw new Error(`${name} is required`);
	return process.argv[index + 1];
}
main().catch((error) => {
	logError("event_indexer_failed", error);
	process.exitCode = 1;
});
