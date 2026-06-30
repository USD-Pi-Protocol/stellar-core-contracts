import fs from "fs";
import { Address, rpc, scValToNative } from "@stellar/stellar-sdk";
import { Config } from "../config/config";
import { Repository } from "../db/db";
import { instanceKey, keyXdr, wasmKey } from "./ledger-keys";

export async function discoverConfiguredContracts(config: Config, repo: Repository, server: rpc.Server): Promise<number> {
    const parsed = JSON.parse(fs.readFileSync(config.deploymentFilePath, "utf8"));
    const deployments = (parsed.deployments || parsed)[config.tag]?.[config.network] || {};
    if (config.registerContractAddress) {
        deployments.RegisterContract = {
            ...(deployments.RegisterContract || {}),
            address: config.registerContractAddress,
        };
    }
    let discovered = 0;

    for (const [name, deployment] of Object.entries<any>(deployments)) {
        if (!deployment?.address) continue;
        const contractId = deployment.address;
        await repo.upsertContract(config.network, contractId, name, "deployments");
        const instance = instanceKey(contractId);
        await repo.upsertStorageKey({
            network: config.network, contractId, contractName: name, storageKind: "instance",
            keyType: "ContractInstance", ledgerKeyXdr: keyXdr(instance),
            provenance: "discovery",
        });
        const response = await server.getLedgerEntries(instance);
        const entry = response.entries[0];
        if (entry) {
            const executable = entry.val.contractData().val().instance().executable();
            if (executable.switch().name === "contractExecutableWasm") {
                const code = wasmKey(executable.wasmHash());
                await repo.upsertStorageKey({
                    network: config.network, contractId, contractName: name, storageKind: "wasm",
                    keyType: "ContractCode", nativeKey: { hash: executable.wasmHash().toString("hex") },
                    ledgerKeyXdr: keyXdr(code),
                    provenance: "discovery",
                });
            }
            const storage = entry.val.contractData().val().instance().storage();
            for (const item of storage || []) {
                collectAddresses(scValToNative(item.val())).forEach(address => {
                    void repo.pool.query(
                        `INSERT INTO indexed_accounts(network,account_id) VALUES($1,$2)
                         ON CONFLICT(network,account_id) DO NOTHING`, [config.network,address],
                    );
                });
            }
        }
        discovered++;
    }
    return discovered;
}

function collectAddresses(value: unknown): string[] {
    const found = new Set<string>();
    const visit = (candidate: unknown) => {
        if (typeof candidate === "string") {
            try { new Address(candidate); found.add(candidate); } catch (_) {}
        } else if (Array.isArray(candidate)) {
            candidate.forEach(visit);
        } else if (candidate && typeof candidate === "object") {
            Object.values(candidate as Record<string, unknown>).forEach(visit);
        }
    };
    visit(value);
    return [...found];
}
