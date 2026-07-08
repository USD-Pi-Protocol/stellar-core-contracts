import dotenv from "dotenv";
import { MultiContractDeployer } from "../deploy/multi-contract-deploy";
import { DeploymentConfig } from "../deploy/contracts.configs";

// ============================================================================
// ScriptContext
//
// Shared bootstrap used by every operational script. Reads env vars, validates
// them, constructs a MultiContractDeployer, and calls deployer.init().
//
// Usage:
//   const ctx = await ScriptContext.load();
//   // ctx.deployer   — ready-to-use MultiContractDeployer
//   // ctx.caller     — public address derived from SOURCE_SECRET
//   // ctx.network    — "testnet" | "mainnet"
//   // ctx.tag        — deployment tag
// ============================================================================

export interface ScriptContext {
    deployer: MultiContractDeployer;
    caller: string;
    network: string;
    tag: string;
}

/**
 * Read-only context — no signing key needed.
 * Accepts SOURCE_ACCOUNT (public key) or falls back to a well-known
 * funded account on each network so simulation has a valid source.
 * SOURCE_SECRET is not required.
 */
export async function loadReadonlyContext(): Promise<ScriptContext> {
    dotenv.config();

    const network = process.env.NETWORK || "";
    if (network !== "testnet" && network !== "mainnet") {
        console.error('❌  NETWORK env must be "testnet" or "mainnet"');
        process.exit(1);
    }

    // Well-known funded accounts used purely as simulation sources.
    // These are public keys only — no secret key is involved.
    const FALLBACK_ACCOUNTS: Record<string, string> = {
        mainnet: "GDYR5F3NCGBDAKN2HRLJFWE5IQ7H56HKSMP2ZKGNMWRPDNKZ5TTN2HXW",
        testnet: "GBVZ73ET5ONOV3DXKAGVJMC6RYHOWAMS5UGY5T3TFXADJEHJEPWKXSBP",
    };

    const readonlyAddress = process.env.SOURCE_ACCOUNT || FALLBACK_ACCOUNTS[network];

    const tag = process.env.TAG || "testing";
    const deploymentsFilePath = process.env.DEPLOYMENT_FILE_PATH || "./deployments.json";

    const config: DeploymentConfig = {
        network: network as "testnet" | "mainnet",
        deployerSecretKey: "readonly",
        readonlyAddress,
        tag,
        deploymentsFilePath,
    };

    const deployer = new MultiContractDeployer(config);
    await deployer.init();

    return { deployer, caller: readonlyAddress, network, tag };
}

export async function loadContext(): Promise<ScriptContext> {
    dotenv.config();

    const network = process.env.NETWORK || "";
    if (network !== "testnet" && network !== "mainnet") {
        console.error('❌  NETWORK env must be "testnet" or "mainnet"');
        process.exit(1);
    }

    const secret = process.env.SOURCE_SECRET || "";
    if (!secret) {
        console.error("❌  SOURCE_SECRET env variable is not set");
        process.exit(1);
    }

    const tag = process.env.TAG || "testing";
    const deploymentsFilePath = process.env.DEPLOYMENT_FILE_PATH || "./deployments.json";

    const config: DeploymentConfig = {
        network: network as "testnet" | "mainnet",
        deployerSecretKey: secret,
        tag,
        deploymentsFilePath,
    };

    const deployer = new MultiContractDeployer(config);
    await deployer.init();

    const caller = deployer.getPublicAddress();

    return { deployer, caller, network, tag };
}

// ============================================================================
// Helpers
// ============================================================================

/**
 * Resolves a contract address from the deployment registry and exits with a
 * clear error if it is not found.
 */
export function requireDeployment(deployer: MultiContractDeployer, contractName: string): string {
    const info = deployer.deploymentManager.getDeployment(
        deployer.tag,
        deployer.network,
        contractName
    );
    if (info === null) {
        console.error(
            `❌  "${contractName}" not found in deployments (tag: ${deployer.tag}, network: ${deployer.network}).`
        );
        console.error(`    Check your DEPLOYMENT_FILE_PATH, TAG, and NETWORK env vars.`);
        process.exit(1);
    }
    return info.address;
}

/**
 * Reads a required numeric env var and exits if it is missing or <= 0.
 */
export function requireEnvInt(name: string): number {
    const raw = process.env[name] || "";
    const val = Number(raw);
    if (!raw || !Number.isInteger(val) || val <= 0) {
        console.error(
            `❌  "${name}" env variable is missing or invalid (got: "${raw}"). Must be a positive integer.`
        );
        process.exit(1);
    }
    return val;
}

/**
 * Reads a required string env var and exits if it is missing or empty.
 */
export function requireEnvStr(name: string): string {
    const val = process.env[name] || "";
    if (!val) {
        console.error(`❌  "${name}" env variable is missing or empty.`);
        process.exit(1);
    }
    return val;
}
