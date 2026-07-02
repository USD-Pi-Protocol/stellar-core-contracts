import { loadConfig } from "../config/config";
import { Repository } from "./db";
import { log, logError } from "../utils/log";

async function main() {
	const repo = new Repository(loadConfig().databaseUrl);
	try {
		await repo.migrate();
		log("database_migration_completed");
	} finally {
		await repo.close();
	}
}
main().catch((error) => {
	logError("database_migration_failed", error);
	process.exitCode = 1;
});
