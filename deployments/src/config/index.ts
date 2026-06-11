import { Networks } from "@stellar/stellar-sdk";
import dotenv from "dotenv";

dotenv.config();

interface NetworkConfig {
    name: string;
    rpcUrl: string;
    networkPassphrase: string;
    sourceSecret: string;
}

export function loadConfig(env: string): NetworkConfig {
    if (env === "testnet") {
        return NETWORK_CONFIG.testnet;
    }
    if (env === "futurenet") {
        return NETWORK_CONFIG.futurenet;
    }
    if (env === "mainnet") {
        return NETWORK_CONFIG.mainnet;
    }
    throw new Error("Invalid env");
}

// ============================================================================
// NETWORK CONFIGURATIONS
// ============================================================================

const NETWORK_CONFIG: Record<string, NetworkConfig> = {
    testnet: {
        name: "Testnet",
        rpcUrl: "https://soroban-testnet.stellar.org",
        networkPassphrase: Networks.TESTNET,
        sourceSecret: process.env.SOURCE_SECRET!,
    },
    futurenet: {
        name: "Futurenet",
        rpcUrl: "https://rpc-futurenet.stellar.org",
        networkPassphrase: Networks.FUTURENET,
        sourceSecret: process.env.SOURCE_SECRET!,
    },
    mainnet: {
        name: "Mainnet",
        rpcUrl: "https://soroban-rpc.mainnet.stellar.org",
        networkPassphrase: Networks.PUBLIC,
        sourceSecret: process.env.SOURCE_SECRET!,
    },
};
