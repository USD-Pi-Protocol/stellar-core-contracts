import fs from "fs";
import path from "path";
import { Address, rpc, xdr } from "@stellar/stellar-sdk";
import { loadConfig } from "../../src/config/config";

async function main() {
    const config = loadConfigWithoutDatabase();
    const server = new rpc.Server(config.rpcUrl);
    const parsed = JSON.parse(fs.readFileSync(config.deploymentFilePath, "utf8"));
    const deployments = (parsed.deployments || parsed)[config.tag]?.[config.network] || {};
    if (config.registerContractAddress) {
        deployments.RegisterContract = { ...(deployments.RegisterContract || {}), address: config.registerContractAddress };
    }

    const latest = (await server.getLatestLedger()).sequence;
    const rows: any[] = [];
    for (const [name, deployment] of Object.entries<any>(deployments)) {
        if (!deployment?.address) continue;
        const key = xdr.LedgerKey.contractData(new xdr.LedgerKeyContractData({
            contract: new Address(deployment.address).toScAddress(),
            key: xdr.ScVal.scvLedgerKeyContractInstance(),
            durability: xdr.ContractDataDurability.persistent(),
        }));
        const response = await server.getLedgerEntries(key);
        const entry = response.entries[0];
        if (!entry) {
            rows.push({ name, address: deployment.address, status: "NOT_LIVE" });
            continue;
        }
        const liveUntil = Number(entry.liveUntilLedgerSeq || 0);
        const permanent = liveUntil === 0;
        const remaining = permanent ? null : liveUntil - latest;
        rows.push({
            name, address: deployment.address, status: permanent ? "PERMANENT" : "LIVE",
            liveUntil: permanent ? null : liveUntil, remaining,
            belowThreshold: permanent ? false : remaining! < 100_000,
        });
    }

    const report = {
        generatedAt: new Date().toISOString(),
        network: config.network,
        scope: {
            contractInstances: true,
            contractCode: false,
            persistentContractData: false,
        },
        registerContractAddress: config.registerContractAddress,
        latestLedger: latest,
        summary: {
            contracts: rows.length,
            live: rows.filter(row => row.status === "LIVE").length,
            permanent: rows.filter(row => row.status === "PERMANENT").length,
            notLive: rows.filter(row => row.status === "NOT_LIVE").length,
            belowThreshold: rows.filter(row => row.belowThreshold).length,
        },
        rows,
    };
    const directory = path.join(process.cwd(), "reports");
    fs.mkdirSync(directory, { recursive: true });
    const timestamp = report.generatedAt.replace(/[:.]/g, "-");
    const output = path.join(directory, `live-validation-${timestamp}.json`);
    fs.writeFileSync(output, JSON.stringify(report, null, 2));
    fs.writeFileSync(path.join(directory, "latest-live-validation.json"), JSON.stringify(report, null, 2));
    console.log(`Live validation saved to ${output}`);
    console.log(JSON.stringify(report.summary, null, 2));
}

function loadConfigWithoutDatabase() {
    const previous = process.env.DATABASE_URL;
    process.env.DATABASE_URL = previous || "postgresql://unused";
    return loadConfig();
}

main().catch(error => { console.error(error); process.exitCode = 1; });
