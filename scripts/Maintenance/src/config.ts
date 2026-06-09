import dotenv from "dotenv";
import { Networks } from "@stellar/stellar-sdk";

dotenv.config();

export interface Config {
    databaseUrl: string;
    rpcUrl: string;
    network: string;
    networkPassphrase: string;
    tag: string;
    deploymentFilePath: string;
    registerContractAddress?: string;
    sourceSecret?: string;
    batchSize: number;
    maxIngestionLag: number;
    ledgerPageSize: number;
    ledgerStart?: number;
}

export function loadConfig(networkOverride?: string): Config {
    const network = networkOverride || process.env.NETWORK || "testnet";
    return {
        databaseUrl: required("DATABASE_URL"),
        rpcUrl: process.env.RPC_URL || (network === "testnet"
            ? "https://soroban-testnet.stellar.org"
            : "https://soroban-rpc.stellar.org"),
        network,
        networkPassphrase: network === "testnet" ? Networks.TESTNET : Networks.PUBLIC,
        tag: process.env.TAG || "stbl-testnet",
        deploymentFilePath: process.env.DEPLOYMENT_FILE_PATH || "./deployments.json",
        registerContractAddress: process.env.REGISTER_CONTRACT_ADDRESS?.replace(/"/g, ""),
        sourceSecret: process.env.SOURCE_SECRET,
        batchSize: Number(process.env.MAINTENANCE_BATCH_SIZE || 50),
        maxIngestionLag: Number(process.env.MAX_INGESTION_LAG || 20),
        ledgerPageSize: Number(process.env.LEDGER_PAGE_SIZE || 100),
        ledgerStart: process.env.LEDGER_START ? Number(process.env.LEDGER_START) : undefined,
    };
}

function required(name: string): string {
    const value = process.env[name];
    if (!value) throw new Error(`${name} is required`);
    return value;
}
