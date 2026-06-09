import { loadConfig } from "./src/config";
import { Repository } from "./src/db";
import { log, logError } from "./src/log";

async function main() {
    const repo = new Repository(loadConfig().databaseUrl);
    try { await repo.migrate(); log("database_migration_completed"); }
    finally { await repo.close(); }
}
main().catch(error => { logError("database_migration_failed", error); process.exitCode = 1; });
