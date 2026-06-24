import http from "http";
import { URL } from "url";
import { loadConfig } from "../config/config";
import { Repository } from "../db/db";
import { log, logError } from "../utils/log";

async function main() {
    const config = loadConfig();
    const repo = new Repository(config.databaseUrl);
    await repo.migrate();
    const port = Number(process.env.API_PORT || 8080);
    const apiKey = process.env.API_KEY;

    const server = http.createServer(async (request, response) => {
        try {
            if (apiKey && request.headers.authorization !== `Bearer ${apiKey}`) return send(response, 401, { error: "unauthorized" });
            const url = new URL(request.url || "/", `http://${request.headers.host || "localhost"}`);
            if (url.pathname === "/health") {
                await repo.pool.query("SELECT 1");
                const coverage = await repo.coverage(config.network, undefined, config.maxIngestionLag);
                return send(response, coverage.maintenanceAllowed ? 200 : 503, { status: coverage.maintenanceAllowed ? "ok" : "degraded", network: config.network, coverage });
            }
            const resource = url.pathname.replace(/^\/v1\//, "");
            if (resource === "coverage") return send(response, 200, await repo.coverage(config.network, undefined, config.maxIngestionLag));
            if (!["holders","roles","blacklists","keys","key-families","runs","status"].includes(resource)) return send(response, 404, { error: "not_found" });
            const limit = Math.min(Math.max(Number(url.searchParams.get("limit") || 100), 1), 1000);
            const offset = Math.max(Number(url.searchParams.get("offset") || 0), 0);
            const rows = await repo.apiQuery(config.network, resource, limit, offset, url.searchParams.get("contractId") || undefined);
            return send(response, 200, { network: config.network, resource, limit, offset, rows });
        } catch (error: any) {
            return send(response, 500, { error: error.message });
        }
    });
    server.listen(port, () => log("maintenance_api_listening", { port, network: config.network }));
    const shutdown = () => server.close(() => void repo.close());
    process.on("SIGINT", shutdown);
    process.on("SIGTERM", shutdown);
}

function send(response: http.ServerResponse, status: number, body: unknown) {
    response.writeHead(status, { "content-type": "application/json" });
    response.end(JSON.stringify(body));
}
main().catch(error => { logError("maintenance_api_failed", error); process.exitCode = 1; });
