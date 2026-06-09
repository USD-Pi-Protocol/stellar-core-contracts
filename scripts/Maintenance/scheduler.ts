import { loadConfig } from "./src/config";
import { Repository } from "./src/db";
import { MaintenanceService } from "./src/maintenance-service";
import { log, logError } from "./src/log";

async function main() {
    const config = loadConfig();
    const interval = Number(process.env.MAINTENANCE_INTERVAL_SECONDS || 86400) * 1000;
    do {
        const repo = new Repository(config.databaseUrl);
        try {
            await repo.migrate();
            const service = new MaintenanceService(config, repo);
            const audit = await service.audit();
            const apply = await service.apply(audit);
            await service.verify(apply);
            log("maintenance_cycle_completed", { audit, apply });
        } catch (error: any) {
            log("maintenance_cycle_failed", { error: error.message });
        } finally { await repo.close(); }
        await new Promise(resolve => setTimeout(resolve, interval));
    } while (true);
}
main().catch(error => { logError("maintenance_scheduler_failed", error); process.exitCode = 1; });
