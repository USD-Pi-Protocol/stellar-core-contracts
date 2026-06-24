import { loadConfig } from "../config/config";
import { Repository } from "../db/db";
import { MaintenanceService } from "../services/maintenance-service";
import { log, logError } from "../utils/log";

async function main() {
    const command = process.argv[2];
    const networkIndex = process.argv.indexOf("--network");
    const config = loadConfig(networkIndex >= 0 ? process.argv[networkIndex + 1] : undefined);
    const repo = new Repository(config.databaseUrl);
    try {
        await repo.migrate();
        const service = new MaintenanceService(config, repo);
        if (command === "plan") log("maintenance_plan", await service.plan());
        else if (command === "audit") log("maintenance_audit_completed", { runId: await service.audit() });
        else if (command === "apply") log("maintenance_apply_completed", { runId: await service.apply(argument("--audit-run")) });
        else if (command === "verify") log("maintenance_verify_completed", { runId: await service.verify(argument("--maintenance-run")) });
        else throw new Error("Usage: maintenance <plan|audit|apply --audit-run ID|verify --maintenance-run ID> [--network NETWORK]");
    } finally { await repo.close(); }
}
function argument(name: string): string {
    const index = process.argv.indexOf(name);
    if (index < 0 || !process.argv[index + 1]) throw new Error(`${name} is required`);
    return process.argv[index + 1];
}
main().catch(error => { logError("maintenance_command_failed", error); process.exitCode = 1; });
