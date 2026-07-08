import path from "path";
import { WASM_FILES } from "../config/wasm.constants";

// ============================================================================
// TYPE DEFINITIONS
// ============================================================================

interface DeploymentConfig {
    network: "testnet" | "mainnet" | "futurenet";
    rpcUrl?: string;
    deployerSecretKey: string;
    /** Required when deployerSecretKey is "readonly" */
    readonlyAddress?: string;
    tag: string;
    deploymentsFilePath?: string;
}

interface ContractConfig {
    name: string;
    wasmPath: string;
    initArgs: any[];
}

// ============================================================================
// CONTRACT DEFINITIONS
// ============================================================================

/**
 * Define your contracts here with their specific configurations
 */

// Usst Contract
function getUsstContractConfig(basePath: string, adminAddress: string): ContractConfig {
    return {
        name: "UsstToken",
        wasmPath: path.join(basePath, "usst_token.wasm"),
        initArgs: [
            { value: adminAddress, type: "address" },
            { value: 18, type: "u32" },
        ],
    };
}

// YLD Contract
function getYldContractConfig(
    basePath: string,
    adminAddress: string,
    baseUri: String
): ContractConfig {
    return {
        name: "YldToken",
        wasmPath: path.join(basePath, "yld_token.wasm"),
        initArgs: [
            { value: adminAddress, type: "address" },
            { value: baseUri, type: "string" },
        ],
    };
}

// Register Contract
function getRegisterContractConfig(
    basePath: string,
    adminAddress: string,
    yld: string,
    usst: string
): ContractConfig {
    return {
        name: "RegisterContract",
        wasmPath: path.join(basePath, "register.wasm"),
        initArgs: [
            { value: adminAddress, type: "address" },
            { value: yld, type: "address" },
            { value: usst, type: "address" },
        ],
    };
}

// Core Contract
function getCoreContractConfig(
    basePath: string,
    adminAddress: string,
    registry: string
): ContractConfig {
    return {
        name: "CoreContract",
        wasmPath: path.join(basePath, "stbl_core.wasm"),
        initArgs: [
            { value: adminAddress, type: "address" },
            { value: registry, type: "address" },
        ],
    };
}

// Oracle Contract
function getOracleContractConfig(
    basePath: string,
    adminAddress: string,
    assetId: number,
    rawOracle: string,
    priceDecimals: number,
    priceThreshold: number
): ContractConfig {
    let name = `Oracle-${assetId}-Contract`;
    return {
        name: name,
        wasmPath: path.join(basePath, "asset_oracle.wasm"),
        initArgs: [
            { value: adminAddress, type: "address" },
            { value: rawOracle, type: "address" },
            { value: priceDecimals, type: "u32" },
            { value: priceThreshold, type: "u64" },
        ],
    };
}

// USDY Oracle Contract (upstream SEP-40 price feed, e.g. for BENJI/USDY)
function getUsdyOracleContractConfig(
    basePath: string,
    adminAddress: string,
    assetId: number,
    assetAddress: string,
    initialPrice: number,
    maxDeviationBps: number,
    maxAgeSeconds: number,
    decimals: number
): ContractConfig {
    // Named per-asset so re-running the deploy script for a different asset
    // never collides with (or silently reuses) another asset's oracle
    // deployment record in deployments.json. To deliberately reuse an
    // already-deployed oracle across assets, set ORACLE_ADDRESS in the
    // asset deployer's environment instead.
    let name = `Usdy-Oracle-${assetId}-Contract`;
    return {
        name: name,
        wasmPath: path.join(basePath, "usdy_rwa_oracle.wasm"),
        initArgs: [
            { value: adminAddress, type: "address" },
            { value: assetAddress, type: "address" },
            { value: initialPrice, type: "i128" },
            { value: maxDeviationBps, type: "u32" },
            { value: maxAgeSeconds, type: "u64" },
            { value: decimals, type: "u32" },
        ],
    };
}

// Issuer Contract
function getIssuerContractConfig(
    basePath: string,
    adminAddress: string,
    contract_type: number,
    registry: string,
    assetId: number
): ContractConfig {
    let name = `Issuer-${assetId}-Contract`;
    let wasmName = "";
    if (contract_type == 1 || contract_type == 2) {
        wasmName = "asset_issuer.wasm";
    }
    if (contract_type == 3 || contract_type == 4) {
        wasmName = "airdrop_asset_issuer.wasm";
    }
    return {
        name: name,
        wasmPath: path.join(basePath, wasmName),
        initArgs: [
            { value: adminAddress, type: "address" },
            { value: registry, type: "address" },
            { value: assetId, type: "u64" },
        ],
    };
}

// Yield Distributor Contract
function getYieldDistributorContractConfig(
    basePath: string,
    adminAddress: string,
    registry: string,
    assetId: number
): ContractConfig {
    let name = `YieldDistributor-${assetId}-Contract`;
    return {
        name: name,
        wasmPath: path.join(basePath, "asset_yield_distributor.wasm"),
        initArgs: [
            { value: adminAddress, type: "address" },
            { value: registry, type: "address" },
            { value: assetId, type: "u64" },
        ],
    };
}

// Stbl Token Contract
function getStblTokenContractConfig(
    basePath: string,
    adminAddress: string,
    tokenName: string,
    tokenSymbol: string,
    tokenDecimals: number
): ContractConfig {
    let name = `${tokenName}-Contract`;
    return {
        name: name,
        wasmPath: path.join(basePath, "stbl_token.wasm"),
        initArgs: [
            { value: adminAddress, type: "address" },
            { value: tokenName, type: "string" },
            { value: tokenSymbol, type: "string" },
            { value: tokenDecimals, type: "u32" },
        ],
    };
}

// Upgrader Contract
function getUpgraderContractConfig(basePath: string, adminAddress: string): ContractConfig {
    let name = `Upgrader-Contract`;
    return {
        name: name,
        wasmPath: path.join(basePath, "contracts_upgrader.wasm"),
        initArgs: [{ value: adminAddress, type: "address" }],
    };
}

export {
    DeploymentConfig,
    ContractConfig,
    getUsstContractConfig,
    getYldContractConfig,
    getRegisterContractConfig,
    getCoreContractConfig,
    getUsdyOracleContractConfig,
    getOracleContractConfig,
    getIssuerContractConfig,
    getYieldDistributorContractConfig,
    getStblTokenContractConfig,
    getUpgraderContractConfig,
};
