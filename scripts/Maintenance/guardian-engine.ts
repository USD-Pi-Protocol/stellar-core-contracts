import { rpc, xdr, Address, scValToNative, Keypair, nativeToScVal, Networks, TransactionBuilder, Operation } from "@stellar/stellar-sdk";
import fs from "fs";
import path from "path";
import dotenv from "dotenv";
import { execSync } from "child_process";
import { MultiContractDeployer, DeploymentConfig } from "./multi-contract-deploy";
import { DeploymentManager } from "./deployment-manager";

dotenv.config();
process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0";

const sleep = (ms: number) => new Promise(resolve => setTimeout(resolve, ms));

const SNAPSHOT_DIR = "PROTOCOL_STATE_SNAPSHOT";

if (!fs.existsSync(SNAPSHOT_DIR)) {
    fs.mkdirSync(SNAPSHOT_DIR, { recursive: true });
}

// TTL Threshold Definitions (aligned with stbl-core-types/src/utils.rs)
const INSTANCE_THRESHOLD = 100000;  // Bump if less than 100,000 ledgers remaining
const PERSISTENT_THRESHOLD = 400000; // Bump if less than 400,000 ledgers remaining

function bigintReplacer(key: string, value: any) {
    if (typeof value === 'bigint') {
        return value.toString();
    }
    if (value instanceof Uint8Array || (value && value.type === 'Buffer')) {
        return Buffer.from(value).toString('hex');
    }
    return value;
}

// Helper to batch query multiple LedgerKeys from Soroban RPC in a single HTTP request (Max 100 per call)
async function fetchLedgerEntriesInBatches(server: rpc.Server, keys: xdr.LedgerKey[], batchSize = 100) {
    const entriesMap = new Map<string, any>();
    
    for (let i = 0; i < keys.length; i += batchSize) {
        const batch = keys.slice(i, i + batchSize);
        try {
            const res = await server.getLedgerEntries(...batch);
            if (res.entries) {
                for (const entry of res.entries) {
                    const keyB64 = entry.key.toXDR("base64");
                    entriesMap.set(keyB64, entry);
                }
            }
        } catch (e: any) {
            console.error(`  [Warning] Batch query failed for chunk ${i}-${i + batchSize}: ${e.message}`);
        }
    }
    return entriesMap;
}

async function main() {
    console.log("--------------------------------------------------------------------------------");
    console.log("STBL Protocol Storage TTL Maintenance & State Snapshot Tool");
    console.log("--------------------------------------------------------------------------------\n");

    let network: string = process.env.NETWORK || "testnet";
    let tag: string = process.env.TAG || "stbl-testnet";
    let sourceSecret: string = process.env.SOURCE_SECRET || "";
    let deploymentFilePath: string = process.env.DEPLOYMENT_FILE_PATH || "./deployments.json";
    let rpcUrl: string = process.env.RPC_URL || "https://soroban-testnet.stellar.org";

    const manager = new DeploymentManager(deploymentFilePath);
    const deployerConfig: DeploymentConfig = {
        network,
        deployerSecretKey: sourceSecret,
        rpcUrl
    };

    const multiContractDeployer = new MultiContractDeployer(deployerConfig);
    const server = new rpc.Server(rpcUrl);

    // Fetch the latest ledger sequence from the network
    const latestLedgerRes = await server.getLatestLedger();
    const latestLedger = latestLedgerRes.sequence;
    console.log(`[Info] Current blockchain sequence: ${latestLedger}`);
    console.log(`[Config] Instance storage threshold: ${INSTANCE_THRESHOLD} ledgers`);
    console.log(`[Config] Persistent storage threshold: ${PERSISTENT_THRESHOLD} ledgers\n`);

    // ==========================================
    // PHASE 1: CRAWL & AUDIT LEDGER STATE
    // ==========================================
    console.log("[1/3] Crawling & auditing current blockchain state...");
    const deployments = JSON.parse(fs.readFileSync(deploymentFilePath, "utf8"));
    const tagDeployments = deployments.deployments[tag]?.testnet || {};

    // Define an object to hold the dynamically discovered contracts
    const contracts: { [name: string]: { address: string } } = {};

    let registerContractAddress = process.env.REGISTER_CONTRACT_ADDRESS || "";
    if (!registerContractAddress) {
        registerContractAddress = tagDeployments["RegisterContract"]?.address || "";
    }

    if (!registerContractAddress) {
        throw new Error("RegisterContract address is missing! Specify REGISTER_CONTRACT_ADDRESS in .env or check deployments.json");
    }

    contracts["RegisterContract"] = { address: registerContractAddress };
    console.log(`[Discovery] Starting dynamic contract discovery using RegisterContract: ${registerContractAddress}...`);

    // 1. Fetch CoreContract, UsstToken, YldToken dynamically from RegisterContract
    try {
        const coreAddress = await multiContractDeployer.readContract(registerContractAddress, "fetch_core");
        if (coreAddress) {
            contracts["CoreContract"] = { address: coreAddress };
            console.log(`  [OK] CoreContract dynamically discovered at: ${coreAddress}`);
        }
    } catch (e: any) {
        console.error(`  [Warning] Failed to fetch CoreContract from Registry: ${e.message}`);
    }

    try {
        const usstAddress = await multiContractDeployer.readContract(registerContractAddress, "fetch_usst_token");
        if (usstAddress) {
            contracts["UsstToken"] = { address: usstAddress };
            console.log(`  [OK] UsstToken dynamically discovered at: ${usstAddress}`);
        }
    } catch (e: any) {
        console.error(`  [Warning] Failed to fetch UsstToken from Registry: ${e.message}`);
    }

    try {
        const yldAddress = await multiContractDeployer.readContract(registerContractAddress, "fetch_yld_token");
        if (yldAddress) {
            contracts["YldToken"] = { address: yldAddress };
            console.log(`  [OK] YldToken dynamically discovered at: ${yldAddress}`);
        }
    } catch (e: any) {
        console.error(`  [Warning] Failed to fetch YldToken from Registry: ${e.message}`);
    }

    // 2. Fetch all asset data and dynamically register RWA tokens, Issuers, Oracles, and Yield Distributors
    let assetCounter = 0;
    try {
        const counterVal = await multiContractDeployer.readContract(registerContractAddress, "fetch_counter");
        assetCounter = Number(counterVal);
        console.log(`  [OK] Total dynamic assets recorded in Registry: ${assetCounter}`);
    } catch (e: any) {
        console.error(`  [Warning] Failed to fetch asset counter from Registry: ${e.message}`);
    }

    for (let id = 1; id <= assetCounter; id++) {
        try {
            const assetData: any = await multiContractDeployer.readContract(registerContractAddress, "fetch_asset_data", [nativeToScVal(id, { type: "u64" })]);
            if (assetData) {
                console.log(`  [Asset Discovery] Processing Asset ID ${id}: ${assetData.name || "Unnamed"}`);
                
                if (assetData.token) {
                    const tokenName = assetData.name ? `${assetData.name}-Contract` : `MockRWA-Token-${id}`;
                    contracts[tokenName] = { address: assetData.token };
                    console.log(`    [OK] RWA Token for Asset ${id} discovered at: ${assetData.token}`);
                }
                if (assetData.issuer) {
                    const issuerName = `Issuer-${id}-Contract`;
                    contracts[issuerName] = { address: assetData.issuer };
                    console.log(`    [OK] Issuer for Asset ${id} discovered at: ${assetData.issuer}`);
                }
                if (assetData.oracle) {
                    const oracleName = `Oracle-${id}-Contract`;
                    contracts[oracleName] = { address: assetData.oracle };
                    console.log(`    [OK] Oracle for Asset ${id} discovered at: ${assetData.oracle}`);
                }
                if (assetData.reward_distributor) {
                    const distributorName = `YieldDistributor-${id}-Contract`;
                    contracts[distributorName] = { address: assetData.reward_distributor };
                    console.log(`    [OK] YieldDistributor for Asset ${id} discovered at: ${assetData.reward_distributor}`);
                }
            }
        } catch (e: any) {
            console.error(`    [Warning] Failed to fetch asset data for ID ${id}: ${e.message}`);
        }
    }

    // 3. Fill in standard infrastructural/governance contracts as fallback if present in deployment file
    const infraKeys = ["PauserContract", "AccessControl", "ContractsUpgrader", "YldSplitter"];
    for (const key of infraKeys) {
        if (tagDeployments[key]?.address) {
            contracts[key] = { address: tagDeployments[key].address };
            console.log(`  [Infra Fallback] Loaded ${key} at: ${contracts[key].address}`);
        }
    }

    // Override manager.getDeployment dynamically to use live discovered addresses
    (manager as any).getDeployment = (tag: string, network: string, name: string) => {
        return contracts[name] ? { address: contracts[name].address } : null;
    };

    const archivedKeys: { name: string; contractAddress: string; keyNative: any; keyHex: string }[] = [];
    const activeStatesInfo: { [key: string]: { ttl: number; persistentKeys: { [subKey: string]: number } } } = {};
    const disabledNftIds = new Set<number>(); // Global tracking of disabled/burned NFTs
    const activeUsers = new Set<string>();

    // Seed active users with deployer keeper address
    if (sourceSecret) {
        try {
            const keypair = Keypair.fromSecret(sourceSecret);
            activeUsers.add(keypair.publicKey());
        } catch (e) {}
    }

    // First, let's extract the YldToken NFT counter from deployments and read it dynamically
    let yldCounter = 0;
    const yldAddress = contracts["YldToken"]?.address;
    if (yldAddress) {
        try {
            const counterVal = await multiContractDeployer.readContract(yldAddress, "get_nft_counter");
            yldCounter = Number(counterVal);
            console.log(`[Info] Active minted NFT count from ledger: ${yldCounter}\n`);
        } catch (e: any) {
            throw new Error(`CRITICAL: Failed to query live NFT counter from YldToken at ${yldAddress}. Aborting run to prevent silent archival of untracked user positions! Error: ${e.message}`);
        }
    } else {
        console.log("  [Info] YldToken not present in deployments. Skipping NFT metadata tracking.");
    }

    for (const [name, data] of Object.entries(contracts)) {
        if (name.includes("MockRWA")) {
            continue;
        }
        console.log(`\n  Crawling State: ${name} (${(data as any).address.slice(0, 8)}...)`);
        const contractFolder = path.join(SNAPSHOT_DIR, name);
        if (!fs.existsSync(contractFolder)) {
            fs.mkdirSync(contractFolder, { recursive: true });
        }

        activeStatesInfo[name] = { ttl: 0, persistentKeys: {} };

        // 1. Audit Instance Storage
        let instanceStorage: any = {};
        let instanceTtl = 0;
        let instanceStatus = "NOT_FOUND";

        try {
            const instanceKey = xdr.LedgerKey.contractData(new xdr.LedgerKeyContractData({
                contract: new Address((data as any).address).toScAddress(),
                key: xdr.ScVal.scvLedgerKeyContractInstance(),
                durability: xdr.ContractDataDurability.persistent()
            }));

            const res = await server.getLedgerEntries(instanceKey);
            if (res.entries[0]) {
                instanceStatus = "LIVE";
                instanceTtl = res.entries[0].liveUntilLedgerSeq || 0;
                activeStatesInfo[name].ttl = instanceTtl;
                const entry = res.entries[0].val.contractData();
                const instance = entry.val().instance();
                const storage = instance.storage();
                if (storage) {
                    for (const e of storage) {
                        const keyNative = scValToNative(e.key());
                        const valNative = scValToNative(e.val());
                        const keyStr = Array.isArray(keyNative) ? keyNative.join("_") : String(keyNative);
                        instanceStorage[keyStr] = valNative;
                    }
                }
            } else {
                instanceStatus = "ARCHIVED";
                archivedKeys.push({
                    name: `${name}_Instance`,
                    contractAddress: (data as any).address,
                    keyNative: "INSTANCE",
                    keyHex: instanceKey.toXDR("hex")
                });
            }
        } catch (e: any) {
            console.error(`    [Warning] Failed to read Instance Storage: ${e.message}`);
        }

        // Dynamic Token name, symbol, decimals, totalSupply and pause status metadata crawling
        const metadata: any = {};
        let isPausedStatus = "UNSUPPORTED";
        if (instanceStatus === "LIVE") {
            try {
                const nameSc = await multiContractDeployer.readContract((data as any).address, "name");
                if (nameSc !== null) metadata.name = String(nameSc);
            } catch (e) {}
            try {
                const symbolSc = await multiContractDeployer.readContract((data as any).address, "symbol");
                if (symbolSc !== null) metadata.symbol = String(symbolSc);
            } catch (e) {}
            try {
                const decimalsSc = await multiContractDeployer.readContract((data as any).address, "decimals");
                if (decimalsSc !== null) metadata.decimals = Number(decimalsSc);
            } catch (e) {}
            try {
                const supplySc = await multiContractDeployer.readContract((data as any).address, "total_supply");
                if (supplySc !== null) metadata.totalSupply = String(supplySc);
            } catch (e) {}
            try {
                if (name === "YldToken") {
                    const counterSc = await multiContractDeployer.readContract((data as any).address, "get_nft_counter");
                    if (counterSc !== null) metadata.nftCounter = Number(counterSc);
                }
            } catch (e) {}
            try {
                const pausedSc = await multiContractDeployer.readContract((data as any).address, "is_paused");
                if (pausedSc !== null) {
                    isPausedStatus = pausedSc ? "PAUSED" : "ACTIVE";
                }
            } catch (e) {}
        }

        const instanceSnapshot = {
            address: (data as any).address,
            status: instanceStatus,
            ttl: instanceTtl,
            isPaused: isPausedStatus,
            metadata: metadata,
            storage: instanceStorage
        };
        fs.writeFileSync(
            path.join(contractFolder, "INSTANCE_STATE.json"),
            JSON.stringify(instanceSnapshot, bigintReplacer, 2)
        );

        // 2. Audit Persistent Storage (Batch Optimized!)
        if (name === "YldToken") {
            const keysToQuery: xdr.LedgerKey[] = [];
            const keyMappings = new Map<string, { id: number; type: "Meta" | "Owner" }>();

            for (let id = 1; id <= yldCounter; id++) {
                const metaKey = xdr.LedgerKey.contractData(new xdr.LedgerKeyContractData({
                    contract: new Address((data as any).address).toScAddress(),
                    key: xdr.ScVal.scvVec([
                        xdr.ScVal.scvSymbol("NftMetaData"),
                        xdr.ScVal.scvU32(id)
                    ]),
                    durability: xdr.ContractDataDurability.persistent()
                }));

                const ownerKey = xdr.LedgerKey.contractData(new xdr.LedgerKeyContractData({
                    contract: new Address((data as any).address).toScAddress(),
                    key: xdr.ScVal.scvVec([
                        xdr.ScVal.scvSymbol("Owner"),
                        xdr.ScVal.scvU32(id)
                    ]),
                    durability: xdr.ContractDataDurability.persistent()
                }));

                keysToQuery.push(metaKey, ownerKey);
                keyMappings.set(metaKey.toXDR("base64"), { id, type: "Meta" });
                keyMappings.set(ownerKey.toXDR("base64"), { id, type: "Owner" });
            }

            console.log(`    [Query] Batch querying ${keysToQuery.length} keys for YldToken...`);
            const entriesMap = await fetchLedgerEntriesInBatches(server, keysToQuery);

            const nftMetadataList: any[] = [];
            const nftOwnersList: any[] = [];

            for (let id = 1; id <= yldCounter; id++) {
                const metaKeyB64 = xdr.LedgerKey.contractData(new xdr.LedgerKeyContractData({
                    contract: new Address((data as any).address).toScAddress(),
                    key: xdr.ScVal.scvVec([xdr.ScVal.scvSymbol("NftMetaData"), xdr.ScVal.scvU32(id)]),
                    durability: xdr.ContractDataDurability.persistent()
                })).toXDR("base64");

                const ownerKeyB64 = xdr.LedgerKey.contractData(new xdr.LedgerKeyContractData({
                    contract: new Address((data as any).address).toScAddress(),
                    key: xdr.ScVal.scvVec([xdr.ScVal.scvSymbol("Owner"), xdr.ScVal.scvU32(id)]),
                    durability: xdr.ContractDataDurability.persistent()
                })).toXDR("base64");

                let tokenUri = "";
                try {
                    const uriSc = await multiContractDeployer.readContract((data as any).address, "token_uri", [nativeToScVal(id, { type: "u32" })]);
                    if (uriSc !== null) tokenUri = String(uriSc);
                } catch (e) {}

                const metaRes = entriesMap.get(metaKeyB64);
                let isDisabled = false;
                if (metaRes) {
                    const entry = metaRes.val.contractData();
                    const ttl = metaRes.liveUntilLedgerSeq;
                    const nativeVal = scValToNative(entry.val());
                    
                    isDisabled = nativeVal.is_disabled === true;
                    if (isDisabled) {
                        disabledNftIds.add(id);
                        nftMetadataList.push({ id, ttl, value: nativeVal, tokenUri, isDisabled: true });
                    } else {
                        nftMetadataList.push({ id, ttl, value: nativeVal, tokenUri });
                    }
                    activeStatesInfo[name].persistentKeys[`NftMetaData_${id}`] = ttl;
                }

                const ownerRes = entriesMap.get(ownerKeyB64);
                if (ownerRes) {
                    const entry = ownerRes.val.contractData();
                    const ttl = ownerRes.liveUntilLedgerSeq;
                    const ownerVal = scValToNative(entry.val());
                    nftOwnersList.push({ id, ttl, value: ownerVal });
                    if (typeof ownerVal === "string") {
                        activeUsers.add(ownerVal);
                    }
                    if (!isDisabled) {
                        activeStatesInfo[name].persistentKeys[`Owner_${id}`] = ttl;
                    }
                } else {
                    nftOwnersList.push({ id, ttl: 0, value: "NOT_CREATED" });
                }
            }

            fs.writeFileSync(path.join(contractFolder, "NFT_METADATA_STATES.json"), JSON.stringify(nftMetadataList, bigintReplacer, 2));
            fs.writeFileSync(path.join(contractFolder, "NFT_OWNER_STATES.json"), JSON.stringify(nftOwnersList, bigintReplacer, 2));
        }

        else if (name === "RegisterContract") {
            if (instanceStorage["Treasury"]) {
                activeUsers.add(instanceStorage["Treasury"]);
            }
            const assetCounter = instanceStorage["AssetCounter"] ? Number(instanceStorage["AssetCounter"]) : 0;
            if (assetCounter > 0) {
                const keysToQuery: xdr.LedgerKey[] = [];
                for (let id = 1; id <= assetCounter; id++) {
                    const assetKey = xdr.LedgerKey.contractData(new xdr.LedgerKeyContractData({
                        contract: new Address((data as any).address).toScAddress(),
                        key: xdr.ScVal.scvVec([
                            xdr.ScVal.scvSymbol("Asset"),
                            xdr.ScVal.scvU64(xdr.Uint64.fromString(id.toString()))
                        ]),
                        durability: xdr.ContractDataDurability.persistent()
                    }));

                    const depositsKey = xdr.LedgerKey.contractData(new xdr.LedgerKeyContractData({
                        contract: new Address((data as any).address).toScAddress(),
                        key: xdr.ScVal.scvVec([
                            xdr.ScVal.scvSymbol("AssetDeposits"),
                            xdr.ScVal.scvU64(xdr.Uint64.fromString(id.toString()))
                        ]),
                        durability: xdr.ContractDataDurability.persistent()
                    }));
                    keysToQuery.push(assetKey, depositsKey);
                }

                console.log(`    [Query] Batch querying ${keysToQuery.length} keys for RegisterContract...`);
                const entriesMap = await fetchLedgerEntriesInBatches(server, keysToQuery);

                const assetsList = [];
                for (let id = 1; id <= assetCounter; id++) {
                    const assetKeyB64 = xdr.LedgerKey.contractData(new xdr.LedgerKeyContractData({
                        contract: new Address((data as any).address).toScAddress(),
                        key: xdr.ScVal.scvVec([xdr.ScVal.scvSymbol("Asset"), xdr.ScVal.scvU64(xdr.Uint64.fromString(id.toString()))]),
                        durability: xdr.ContractDataDurability.persistent()
                    })).toXDR("base64");

                    const depositsKeyB64 = xdr.LedgerKey.contractData(new xdr.LedgerKeyContractData({
                        contract: new Address((data as any).address).toScAddress(),
                        key: xdr.ScVal.scvVec([xdr.ScVal.scvSymbol("AssetDeposits"), xdr.ScVal.scvU64(xdr.Uint64.fromString(id.toString()))]),
                        durability: xdr.ContractDataDurability.persistent()
                    })).toXDR("base64");

                    let assetDef = null;
                    let assetTtl = 0;
                    let depositsVal = "0";
                    let depositsTtl = 0;

                    const assetRes = entriesMap.get(assetKeyB64);
                    if (assetRes) {
                        assetDef = scValToNative(assetRes.val.contractData().val());
                        assetTtl = assetRes.liveUntilLedgerSeq;
                        activeStatesInfo[name].persistentKeys[`Asset_${id}`] = assetTtl;
                    }

                    const depositsRes = entriesMap.get(depositsKeyB64);
                    if (depositsRes) {
                        depositsVal = scValToNative(depositsRes.val.contractData().val());
                        depositsTtl = depositsRes.liveUntilLedgerSeq;
                        activeStatesInfo[name].persistentKeys[`AssetDeposits_${id}`] = depositsTtl;
                    }

                    if (assetDef) {
                        assetsList.push({ id, definition: assetDef, assetTtl, deposits: depositsVal, depositsTtl });
                    }
                }
                fs.writeFileSync(path.join(contractFolder, "ASSETS_STATE_SNAPSHOT.json"), JSON.stringify(assetsList, bigintReplacer, 2));
            }
        }

        else if (name.startsWith("YieldDistributor")) {
            const keysToQuery: xdr.LedgerKey[] = [];
            
            for (let id = 1; id <= yldCounter; id++) {
                const stakingKey = xdr.LedgerKey.contractData(new xdr.LedgerKeyContractData({
                    contract: new Address((data as any).address).toScAddress(),
                    key: xdr.ScVal.scvVec([
                        xdr.ScVal.scvSymbol("StakingData"),
                        xdr.ScVal.scvU64(xdr.Uint64.fromString(id.toString()))
                    ]),
                    durability: xdr.ContractDataDurability.persistent()
                }));
                keysToQuery.push(stakingKey);
            }

            console.log(`    [Query] Batch querying ${keysToQuery.length} keys for ${name}...`);
            const entriesMap = await fetchLedgerEntriesInBatches(server, keysToQuery);

            const stakingDataList = [];
            for (let id = 1; id <= yldCounter; id++) {
                const stakingKeyB64 = xdr.LedgerKey.contractData(new xdr.LedgerKeyContractData({
                    contract: new Address((data as any).address).toScAddress(),
                    key: xdr.ScVal.scvVec([xdr.ScVal.scvSymbol("StakingData"), xdr.ScVal.scvU64(xdr.Uint64.fromString(id.toString()))]),
                    durability: xdr.ContractDataDurability.persistent()
                })).toXDR("base64");

                const stakingRes = entriesMap.get(stakingKeyB64);
                if (stakingRes) {
                    const entry = stakingRes.val.contractData();
                    const ttl = stakingRes.liveUntilLedgerSeq;
                    stakingDataList.push({ id, ttl, value: scValToNative(entry.val()) });
                    activeStatesInfo[name].persistentKeys[`StakingData_${id}`] = ttl;
                }
            }

            if (stakingDataList.length > 0) {
                fs.writeFileSync(path.join(contractFolder, "STAKING_DATA_SNAPSHOT.json"), JSON.stringify(stakingDataList, bigintReplacer, 2));
            }
        }
    }

    // PHASE 1.5: Dynamic USST User Balance & Blacklist Crawling & Auditing
    const usstAddress = contracts["UsstToken"]?.address;
    if (usstAddress && activeUsers.size > 0) {
        console.log(`\n  Dynamic Auditing: USST Token Holder Balances and Blacklist status (${activeUsers.size} active wallets found)`);
        const queryKeys: xdr.LedgerKey[] = [];
        const balanceMappings = new Map<string, string>(); // base64 -> userAddress
        const blacklistMappings = new Map<string, string>(); // base64 -> userAddress

        for (const user of activeUsers) {
            // 1. Balance Key
            const balKey = xdr.LedgerKey.contractData(new xdr.LedgerKeyContractData({
                contract: new Address(usstAddress).toScAddress(),
                key: xdr.ScVal.scvVec([
                    xdr.ScVal.scvSymbol("Balance"),
                    new Address(user).toScVal()
                ]),
                durability: xdr.ContractDataDurability.persistent()
            }));
            queryKeys.push(balKey);
            balanceMappings.set(balKey.toXDR("base64"), user);

            // 2. Blacklisted Key
            const blackKey = xdr.LedgerKey.contractData(new xdr.LedgerKeyContractData({
                contract: new Address(usstAddress).toScAddress(),
                key: xdr.ScVal.scvVec([
                    xdr.ScVal.scvSymbol("Blacklisted"),
                    new Address(user).toScVal()
                ]),
                durability: xdr.ContractDataDurability.persistent()
            }));
            queryKeys.push(blackKey);
            blacklistMappings.set(blackKey.toXDR("base64"), user);
        }

        console.log(`    [Query] Batch querying ${queryKeys.length} ledger entries (balances & blacklists) for UsstToken...`);
        try {
            const entries = await fetchLedgerEntriesInBatches(server, queryKeys);
            const usstBalancesReport = [];
            const usstBlacklistReport = [];
            
            for (const [keyB64, entry] of entries.entries()) {
                if (balanceMappings.has(keyB64)) {
                    const user = balanceMappings.get(keyB64)!;
                    const ttl = entry.liveUntilLedgerSeq || 0;
                    const nativeVal = scValToNative(entry.val.contractData().val());
                    
                    usstBalancesReport.push({ user, ttl, balance: nativeVal });
                    if (activeStatesInfo["UsstToken"]) {
                        activeStatesInfo["UsstToken"].persistentKeys[`Balance_${user}`] = ttl;
                    }
                } else if (blacklistMappings.has(keyB64)) {
                    const user = blacklistMappings.get(keyB64)!;
                    const ttl = entry.liveUntilLedgerSeq || 0;
                    const isBlacked = scValToNative(entry.val.contractData().val());
                    
                    if (isBlacked === true) {
                        usstBlacklistReport.push({ user, ttl, isBlacklisted: true });
                        if (activeStatesInfo["UsstToken"]) {
                            activeStatesInfo["UsstToken"].persistentKeys[`Blacklisted_${user}`] = ttl;
                        }
                    }
                }
            }
            
            const usstFolder = path.join(SNAPSHOT_DIR, "UsstToken");
            if (!fs.existsSync(usstFolder)) {
                fs.mkdirSync(usstFolder, { recursive: true });
            }
            fs.writeFileSync(path.join(usstFolder, "USER_BALANCES.json"), JSON.stringify(usstBalancesReport, bigintReplacer, 2));
            fs.writeFileSync(path.join(usstFolder, "USER_BLACKLIST.json"), JSON.stringify(usstBlacklistReport, bigintReplacer, 2));
            console.log(`    [OK] Audited USST balances: recorded ${usstBalancesReport.length} active holders.`);
            console.log(`    [OK] Audited USST blacklists: recorded ${usstBlacklistReport.length} blacklisted wallets.`);
        } catch (e: any) {
            console.error(`    [Warning] Failed to batch crawl USST entries: ${e.message}`);
        }
    }

    // PHASE 1.6: Dynamic Access Control Role Auditing
    console.log(`\n  Dynamic Auditing: Access Control Roles Across All Active Contracts...`);
    const standardRoles = [
        "DEFAULT_ADMIN_ROLE",
        "BRIDGE_ROLE",
        "PAUSE_ROLE",
        "MINTER_ROLE",
        "LIST_MANAGER_ROLE",
        "REGISTER_ROLE",
        "UPGRADER_ROLE",
        "EMERGENCY_ROLE",
        "YLD_SPLITTER_ROLE",
        "YIELD_DISTRIBUTOR_ROLE"
    ];
    const roleKeys: xdr.LedgerKey[] = [];
    const roleMappings = new Map<string, { contractName: string, role: string, account: string }>();

    for (const [name, data] of Object.entries(contracts)) {
        if (name.includes("MockRWA")) {
            continue;
        }
        const contractAddr = (data as any).address;
        for (const account of activeUsers) {
            try {
                new Address(account);
            } catch (e) {
                continue;
            }
            for (const role of standardRoles) {
                const roleKey = xdr.LedgerKey.contractData(new xdr.LedgerKeyContractData({
                    contract: new Address(contractAddr).toScAddress(),
                    key: xdr.ScVal.scvVec([
                        xdr.ScVal.scvSymbol("RoleUser"),
                        nativeToScVal(role, { type: "string" }),
                        new Address(account).toScVal()
                    ]),
                    durability: xdr.ContractDataDurability.persistent()
                }));
                const b64 = roleKey.toXDR("base64");
                roleKeys.push(roleKey);
                roleMappings.set(b64, { contractName: name, role, account });
            }
        }
    }

    console.log(`    [Query] Batch querying ${roleKeys.length} potential role keys...`);
    try {
        const roleEntries = await fetchLedgerEntriesInBatches(server, roleKeys);
        const rolesPerContract = new Map<string, any[]>();

        for (const [b64, entry] of roleEntries.entries()) {
            const meta = roleMappings.get(b64)!;
            const ttl = entry.liveUntilLedgerSeq || 0;
            const isGranted = scValToNative(entry.val.contractData().val()) === true;

            if (isGranted) {
                if (!rolesPerContract.has(meta.contractName)) {
                    rolesPerContract.set(meta.contractName, []);
                }
                rolesPerContract.get(meta.contractName)!.push({ role: meta.role, account: meta.account, ttl });

                if (activeStatesInfo[meta.contractName]) {
                    activeStatesInfo[meta.contractName].persistentKeys[`RoleUser_${meta.role}_${meta.account}`] = ttl;
                }
            }
        }

        for (const [name, list] of rolesPerContract.entries()) {
            const contractFolder = path.join(SNAPSHOT_DIR, name);
            if (!fs.existsSync(contractFolder)) {
                fs.mkdirSync(contractFolder, { recursive: true });
            }
            fs.writeFileSync(path.join(contractFolder, "ACCESS_CONTROL_ROLES.json"), JSON.stringify(list, bigintReplacer, 2));
            console.log(`    [OK] Recorded ${list.length} active roles for ${name}`);
        }
    } catch (e: any) {
        console.error(`    [Warning] Failed to batch crawl Access Control roles: ${e.message}`);
    }

    // Helper to generate the Master State JSON report
    const generateMasterReport = (phase: string) => {
        const report = {
            timestamp: new Date().toISOString(),
            executionPhase: phase,
            latestLedgerSequence: latestLedger,
            instanceSafetyThreshold: INSTANCE_THRESHOLD,
            persistentSafetyThreshold: PERSISTENT_THRESHOLD,
            summary: {
                totalActiveArchivedKeysHealed: archivedKeys.length,
                mintedNftCount: yldCounter,
                disabledNftCount: disabledNftIds.size
            },
            contracts: {} as any
        };

        for (const [name, data] of Object.entries(contracts)) {
            const info = activeStatesInfo[name];
            if (info) {
                const instanceRemaining = info.ttl > 0 ? (info.ttl === 999999999 ? "INFINITY" : info.ttl - latestLedger) : 0;
                const instanceStatus = info.ttl === 0 ? "ARCHIVED" : (instanceRemaining !== "INFINITY" && (instanceRemaining as number) < INSTANCE_THRESHOLD ? "NEEDS_TOUCH" : "SAFE");

                const persistentKeysReport = {} as any;
                for (const [subKey, ttl] of Object.entries(info.persistentKeys)) {
                    const remaining = ttl === 999999999 ? "INFINITY" : ttl - latestLedger;
                    const status = ttl === 999999999 ? "DISABLED" : (remaining !== "INFINITY" && (remaining as number) < PERSISTENT_THRESHOLD ? "NEEDS_TOUCH" : "SAFE");
                    persistentKeysReport[subKey] = {
                        ttl,
                        remainingLife: remaining,
                        status
                    };
                }

                report.contracts[name] = {
                    address: (data as any).address,
                    instance: {
                        ttl: info.ttl,
                        remainingLife: instanceRemaining,
                        status: instanceStatus
                    },
                    persistentKeys: persistentKeysReport
                };
            }
        }

        fs.writeFileSync(
            path.join(SNAPSHOT_DIR, "MASTER_STATE_REPORT.json"),
            JSON.stringify(report, bigintReplacer, 2)
        );
        console.log(`\n  [File] MASTER_STATE_REPORT.json successfully written [Phase: ${phase}]`);
    };

    // Generate midway audit report
    generateMasterReport("MIDWAY_AUDIT");

    console.log(`\n  [OK] Crawl completed. Found ${archivedKeys.length} active archived keys to heal.`);

    // ==========================================
    // PHASE 2: AUTOMATIC LEDGER UNARCHIVING
    // ==========================================
    console.log("\n[2/3] Auto-healing and restoring archived keys...");
    if (archivedKeys.length === 0) {
        console.log("  [OK] All active system keys are fully active. No unarchiving required!");
    } else {
        console.log(`  [Warning] Detected ${archivedKeys.length} active archived state entries. Triggering restorations...`);
        for (const entry of archivedKeys) {
            console.log(`  Restoring: ${entry.name}...`);
            try {
                execSync(`npx -y stellar-cli contract restore --key ${entry.keyHex} --source-secret ${sourceSecret} --network ${network}`, { stdio: "inherit" });
                console.log(`    [OK] Successfully restored: ${entry.name}`);
            } catch (err: any) {
                console.error(`    [Error] Failed to restore ${entry.name}: ${err.message}`);
            }
        }
    }

    // ==========================================
    // PHASE 3: THRESHOLD-SELECTIVE HEARTBEAT TTL EXTENSIONS
    // ==========================================
    console.log("\n[3/3] Initiating selective heartbeat TTL extensions...");
    try {
        // --- Helper for checking if Instance TTL is below threshold ---
        const shouldTouchInstance = (contractName: string): boolean => {
            const ttl = activeStatesInfo[contractName]?.ttl || 0;
            if (ttl === 0) return true; // Touch if unknown or empty
            const remaining = ttl - latestLedger;
            const touch = remaining < INSTANCE_THRESHOLD;
            console.log(`  [Audit] Instance: ${contractName} | TTL: ${ttl} | Remaining: ${remaining} | Touch: ${touch ? "YES" : "SKIP"}`);
            return touch;
        };

        // --- Helper for checking if Persistent Key TTL is below threshold ---
        const shouldTouchPersistent = (contractName: string, subKey: string): boolean => {
            const ttl = activeStatesInfo[contractName]?.persistentKeys[subKey];
            if (ttl === undefined) {
                // Key never existed/minted on-chain (e.g. empty staking/metadata slot)
                return false; 
            }
            if (ttl === 999999999) {
                console.log(`    [Audit] Persistent: ${subKey} | TTL: DISABLED | Remaining: INFINITY | Touch: SKIP (DISABLED NFT)`);
                return false;
            }
            if (ttl === 0) {
                console.log(`    [Audit] Persistent: ${subKey} | TTL: RESTORED | Remaining: 0 | Touch: YES`);
                return true; 
            }
            const remaining = ttl - latestLedger;
            const touch = remaining < PERSISTENT_THRESHOLD;
            console.log(`    [Audit] Persistent: ${subKey} | TTL: ${ttl} | Remaining: ${remaining} | Touch: ${touch ? "YES" : "SKIP"}`);
            return touch;
        };

        const updateInstanceTTLInMemory = (contractName: string) => {
            if (activeStatesInfo[contractName]) {
                activeStatesInfo[contractName].ttl = latestLedger + 3110400; // Extend to full ~6 months
            }
        };

        const updatePersistentTTLInMemory = (contractName: string, subKey: string) => {
            if (activeStatesInfo[contractName]?.persistentKeys) {
                activeStatesInfo[contractName].persistentKeys[subKey] = latestLedger + 3110400; // Extend to full ~6 months
            }
        };

        console.log("SECTION 1: Registry Deep-State Extension");
        const reg = manager.getDeployment(tag, network, "RegisterContract");
        if (reg) {
            const touchInstance = shouldTouchInstance("RegisterContract");
            const counter = await multiContractDeployer.readContract(reg.address, "fetch_counter");
            console.log(`  Registry Asset Counter: ${counter}`);
            for (let i = 1; i <= Number(counter); i++) {
                const arg = [nativeToScVal(i, { type: "u64" })];
                console.log(`  Checking Asset ID ${i} Persistent keys...`);
                
                const touchAsset = shouldTouchPersistent("RegisterContract", `Asset_${i}`);
                if (touchAsset) {
                    const ok = await multiContractDeployer.invokeContract(reg.address, "fetch_asset_data", arg);
                    if (ok) updatePersistentTTLInMemory("RegisterContract", `Asset_${i}`);
                }

                const touchDeposits = shouldTouchPersistent("RegisterContract", `AssetDeposits_${i}`);
                if (touchDeposits) {
                    const ok = await multiContractDeployer.invokeContract(reg.address, "fetch_deposits", arg);
                    if (ok) updatePersistentTTLInMemory("RegisterContract", `AssetDeposits_${i}`);
                }
            }

            if (touchInstance) {
                let ok1 = await multiContractDeployer.invokeContract(reg.address, "fetch_usst_token");
                let ok2 = await multiContractDeployer.invokeContract(reg.address, "fetch_yld_token");
                let ok3 = await multiContractDeployer.invokeContract(reg.address, "fetch_core");
                let ok4 = await multiContractDeployer.invokeContract(reg.address, "fetch_treasury");
                if (ok1 || ok2 || ok3 || ok4) updateInstanceTTLInMemory("RegisterContract");
            }
        }

        console.log("\nSECTION 2: Core Accounting & Settlement Extension");
        const core = manager.getDeployment(tag, network, "CoreContract");
        if (core) {
            if (shouldTouchInstance("CoreContract")) {
                const coreStates = ["version", "fetch_usst_token", "fetch_yld_token", "fetch_registry"];
                let anyOk = false;
                for (const fn of coreStates) {
                    const ok = await multiContractDeployer.invokeContract(core.address, fn);
                    if (ok) anyOk = true;
                }
                if (anyOk) updateInstanceTTLInMemory("CoreContract");
            }
        }

        console.log("\nSECTION 3: Token Metadata & NFT Slot Protection");
        const yld = manager.getDeployment(tag, network, "YldToken");
        if (yld) {
            const touchInstance = shouldTouchInstance("YldToken");
            if (touchInstance) {
                await multiContractDeployer.invokeContract(yld.address, "get_nft_counter");
                await multiContractDeployer.invokeContract(yld.address, "version");
                updateInstanceTTLInMemory("YldToken");
            }
            
            console.log(`  Total NFT Slots found: ${yldCounter}. Checking slot thresholds...`);
            for (let id = 1; id <= yldCounter; id++) {
                const touchMeta = shouldTouchPersistent("YldToken", `NftMetaData_${id}`);
                if (touchMeta) {
                    try {
                        const arg = [nativeToScVal(id, { type: "u32" })];
                        const ok = await multiContractDeployer.invokeContract(yld.address, "get_nft_data", arg);
                        if (ok) updatePersistentTTLInMemory("YldToken", `NftMetaData_${id}`);
                    } catch (err: any) {
                        console.log(`    [Warning] NftMetaData_${id} touch skipped (Token possibly unminted/burned): ${err.message}`);
                    }
                }

                const touchOwner = shouldTouchPersistent("YldToken", `Owner_${id}`);
                if (touchOwner) {
                    try {
                        const arg = [nativeToScVal(id, { type: "u32" })];
                        const ok = await multiContractDeployer.invokeContract(yld.address, "owner_of", arg);
                        if (ok) updatePersistentTTLInMemory("YldToken", `Owner_${id}`);
                    } catch (err: any) {
                        console.log(`    [Warning] Owner_${id} touch skipped (Token possibly unminted/burned): ${err.message}`);
                    }
                }
            }
        }

        console.log("\nSECTION 3.5: USST User Balance and Blacklist Key Protections");
        const usstDep = manager.getDeployment(tag, network, "UsstToken");
        if (usstDep) {
            const activeBalances = Object.keys(activeStatesInfo["UsstToken"]?.persistentKeys || {}).filter(k => k.startsWith("Balance_"));
            console.log(`  Auditing ${activeBalances.length} active USST user balances...`);
            for (const key of activeBalances) {
                const user = key.replace("Balance_", "");
                const touchBal = shouldTouchPersistent("UsstToken", key);
                if (touchBal) {
                    try {
                        console.log(`  Bumping USST balance key for active user: ${user.slice(0, 8)}...`);
                        const arg = [new Address(user).toScVal()];
                        const ok = await multiContractDeployer.invokeContract(usstDep.address, "balance", arg);
                        if (ok) updatePersistentTTLInMemory("UsstToken", key);
                    } catch (err: any) {
                        console.log(`    [Warning] Balance touch for ${user} skipped or failed: ${err.message}`);
                    }
                }
            }

            const activeBlacklists = Object.keys(activeStatesInfo["UsstToken"]?.persistentKeys || {}).filter(k => k.startsWith("Blacklisted_"));
            console.log(`  Auditing ${activeBlacklists.length} active USST blacklisted wallets...`);
            for (const key of activeBlacklists) {
                const user = key.replace("Blacklisted_", "");
                const touchBlack = shouldTouchPersistent("UsstToken", key);
                if (touchBlack) {
                    try {
                        console.log(`  Bumping USST blacklist key for active user: ${user.slice(0, 8)}...`);
                        const arg = [new Address(user).toScVal()];
                        const ok = await multiContractDeployer.invokeContract(usstDep.address, "is_blacklisted", arg);
                        if (ok) updatePersistentTTLInMemory("UsstToken", key);
                    } catch (err: any) {
                        console.log(`    [Warning] Blacklist touch for ${user} skipped or failed: ${err.message}`);
                    }
                }
            }
        }

        console.log("\nSECTION 4: Staking & Yield Distributors Protection");
        const ydKeys = Object.keys(contracts).filter(k => k.startsWith("YieldDistributor-"));
        for (const distName of ydKeys) {
            const dist = manager.getDeployment(tag, network, distName);
            if (dist) {
                console.log(`  Securing Yield Distributor: ${distName} (${dist.address.slice(0, 8)})...`);
                const touchInstance = shouldTouchInstance(distName);
                if (touchInstance) {
                    await multiContractDeployer.invokeContract(dist.address, "version");
                    await multiContractDeployer.invokeContract(dist.address, "fetch_asset_id");
                    await multiContractDeployer.invokeContract(dist.address, "fetch_registry");
                    await multiContractDeployer.invokeContract(dist.address, "fetch_previous_distribution");
                    await multiContractDeployer.invokeContract(dist.address, "fetch_total_supply");
                    await multiContractDeployer.invokeContract(dist.address, "fetch_reward_index");
                    updateInstanceTTLInMemory(distName);
                }

                if (yld) {
                    for (let id = 1; id <= yldCounter; id++) {
                        const touchStaking = shouldTouchPersistent(distName, `StakingData_${id}`);
                        if (touchStaking) {
                            try {
                                const arg = [nativeToScVal(id, { type: "u64" })];
                                const ok = await multiContractDeployer.invokeContract(dist.address, "fetch_staking_data", arg);
                                if (ok) updatePersistentTTLInMemory(distName, `StakingData_${id}`);
                            } catch (err: any) {
                                console.log(`    [Warning] ${distName} StakingData_${id} touch skipped (Position possibly empty/unminted): ${err.message}`);
                            }
                        }
                    }
                }
            }
        }

        console.log("\nSECTION 5: Infrastructure & Governance");
        const infra = ["PauserContract", "AccessControl", "ContractsUpgrader", "YldSplitter"];
        for (const key of infra) {
            const dep = manager.getDeployment(tag, network, key);
            if (dep) {
                if (shouldTouchInstance(key)) {
                    const ok = await multiContractDeployer.invokeContract(dep.address, "version");
                    if (ok) updateInstanceTTLInMemory(key);
                }
            }
        }

        console.log("\nSECTION 6: Asset Issuers, Oracles, and RWAs (Auto-Dynamic Instance Bumping)");
        const customTouchedContracts = new Set<string>([
            "RegisterContract",
            "CoreContract",
            "YldToken",
            "PauserContract",
            "AccessControl",
            "ContractsUpgrader",
            "YldSplitter"
        ]);

        for (const [name, data] of Object.entries(contracts)) {
            if (customTouchedContracts.has(name) || name.startsWith("YieldDistributor-") || name.includes("MockRWA")) {
                continue;
            }

            if (shouldTouchInstance(name)) {
                console.log(`  Bumping instance for dynamic contract: ${name} (${(data as any).address.slice(0, 8)})...`);
                try {
                    let ok = false;
                    try {
                        // Try standard custom version endpoint first
                        ok = await multiContractDeployer.invokeContract((data as any).address, "version");
                    } catch (e1) {
                        // Fallback to standard fungible token decimals view method
                        console.log(`    [Info] 'version' call unsupported on ${name}. Falling back to standard 'decimals' call...`);
                        ok = await multiContractDeployer.invokeContract((data as any).address, "decimals");
                    }
                    if (ok) {
                        updateInstanceTTLInMemory(name);
                        console.log(`    [OK] Successfully touched instance of ${name}`);
                    }
                } catch (err: any) {
                    console.log(`    [Warning] Auto-dynamic touch for ${name} instance skipped or failed: ${err.message}`);
                }
            }
        }

        console.log("\nSECTION 7: Access Control Roles Protection");
        for (const [name, data] of Object.entries(contracts)) {
            if (name.includes("MockRWA")) {
                continue;
            }
            const contractAddress = (data as any).address;
            const info = activeStatesInfo[name];
            if (info && info.persistentKeys) {
                const roleKeys = Object.keys(info.persistentKeys).filter(k => k.startsWith("RoleUser_"));
                if (roleKeys.length > 0) {
                    console.log(`  Auditing ${roleKeys.length} active roles for ${name}...`);
                    for (const key of roleKeys) {
                        const touchRole = shouldTouchPersistent(name, key);
                        if (touchRole) {
                            const account = key.slice(-56);
                            const role = key.slice("RoleUser_".length, -57);
                            try {
                                console.log(`  Bumping role key: ${role} for ${account.slice(0, 8)} on ${name}...`);
                                const args = [
                                    new Address(account).toScVal(),
                                    nativeToScVal(role, { type: "string" })
                                ];
                                const ok = await multiContractDeployer.invokeContract(contractAddress, "has_role", args);
                                if (ok) updatePersistentTTLInMemory(name, key);
                            } catch (err: any) {
                                console.log(`    [Warning] Role touch check failed/skipped for ${role} on ${name}: ${err.message}`);
                            }
                        }
                    }
                }
            }
        }

        // Generate final healthy report reflecting all updated TTLs!
        generateMasterReport("FINAL_HEALTHY");

        console.log("\n" + "=".repeat(80));
        console.log("STBL Protocol Storage TTL Maintenance & State Snapshot Tool - SUCCESSFUL RUN COMPLETE");
        console.log("=".repeat(80));

    } catch (e: any) {
        console.error("Maintenance run failed:", e.message);
    }
}

main().catch(console.error);
