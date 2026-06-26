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
			if (apiKey && request.headers.authorization !== `Bearer ${apiKey}`)
				return send(response, 401, { error: "unauthorized" });
			const url = new URL(
				request.url || "/",
				`http://${request.headers.host || "localhost"}`,
			);
			if (url.pathname === "/health") {
				await repo.pool.query("SELECT 1");
				const coverage = await repo.coverage(
					config.network,
					undefined,
					config.maxIngestionLag,
				);
				return send(response, coverage.maintenanceAllowed ? 200 : 503, {
					status: coverage.maintenanceAllowed ? "ok" : "degraded",
					network: config.network,
					coverage,
				});
			}
			if (url.pathname.startsWith("/read/")) {
				const parts = url.pathname.split("/").filter(Boolean);
				if (parts.length < 3)
					return send(response, 400, {
						error: "Invalid path. Expected /read/:contractName/:functionName",
					});
				const contractName = parts[1];
				const functionName = parts[2];

				let params: string[] = [];
				try {
					const paramStr =
						url.searchParams.get("param") ||
						url.searchParams.get("params");
					if (paramStr) params = JSON.parse(paramStr);
				} catch (err) {
					return send(response, 400, {
						error: "Invalid JSON in params",
					});
				}

				// 1. Look up contract address by name
				const contractRow = await repo.pool.query(
					"SELECT contract_id FROM contracts WHERE network=$1 AND name=$2 LIMIT 1",
					[config.network, contractName],
				);
				if (contractRow.rows.length === 0) {
					// Try exact match or match ignoring case
					const contractRowLoose = await repo.pool.query(
						"SELECT contract_id FROM contracts WHERE network=$1 AND name ILIKE $2 LIMIT 1",
						[config.network, `%${contractName}%`],
					);
					if (contractRowLoose.rows.length === 0)
						return send(response, 404, {
							error: "Contract not found",
							contractName,
						});
					var contractId = contractRowLoose.rows[0].contract_id;
				} else {
					var contractId = contractRow.rows[0].contract_id;
				}

				// 2. Execute SQL Reader logic
				try {
					const result = await repo.contractReaderQuery(
						config.network,
						contractId,
						functionName,
						params,
					);
					return send(response, 200, {
						contractName,
						contractAddress: contractId,
						functionName,
						result,
					});
				} catch (err: any) {
					if (err.message.includes("not supported"))
						return send(response, 404, {
							error: "Function not found or unsupported",
							contractName,
							functionName,
						});
					return send(response, 400, { error: err.message });
				}
			}

			if (url.pathname.startsWith("/nfts/")) {
				const userAddress = url.pathname.split("/").filter(Boolean)[1];
				if (!userAddress)
					return send(response, 400, {
						error: "Missing user address. Expected /nfts/:userAddress",
					});
				const nfts = await repo.getUserNFTsAllIssuers(
					config.network,
					userAddress,
				);
				return send(response, 200, {
					network: config.network,
					userAddress,
					total: nfts.length,
					nfts,
				});
			}

			const resource = url.pathname.replace(/^\/v1\//, "");
			if (resource === "coverage")
				return send(
					response,
					200,
					await repo.coverage(
						config.network,
						undefined,
						config.maxIngestionLag,
					),
				);
			if (
				![
					"holders",
					"roles",
					"blacklists",
					"keys",
					"key-families",
					"runs",
					"status",
				].includes(resource)
			)
				return send(response, 404, { error: "not_found" });
			const limit = Math.min(
				Math.max(Number(url.searchParams.get("limit") || 100), 1),
				1000,
			);
			const offset = Math.max(
				Number(url.searchParams.get("offset") || 0),
				0,
			);
			const rows = await repo.apiQuery(
				config.network,
				resource,
				limit,
				offset,
				url.searchParams.get("contractId") || undefined,
			);
			return send(response, 200, {
				network: config.network,
				resource,
				limit,
				offset,
				rows,
			});
		} catch (error: any) {
			return send(response, 500, { error: error.message });
		}
	});
	server.listen(port, () =>
		log("maintenance_api_listening", { port, network: config.network }),
	);
	const shutdown = () => server.close(() => void repo.close());
	process.on("SIGINT", shutdown);
	process.on("SIGTERM", shutdown);
}

function send(response: http.ServerResponse, status: number, body: unknown) {
	response.writeHead(status, { "content-type": "application/json" });
	response.end(JSON.stringify(body));
}
main().catch((error) => {
	logError("maintenance_api_failed", error);
	process.exitCode = 1;
});
