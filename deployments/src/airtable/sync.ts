import dotenv from "dotenv";
import { DeploymentManager, ContractDeployment } from "../deployment-manager";
import { createAirtableClient, getAirtableConfig } from "./airtable";

// ============================================================================
// MAIN SYNC FUNCTION
// ============================================================================

async function syncAirTable() {
    dotenv.config();

    console.log("=".repeat(80));
    console.log("🔄 AIRTABLE DEPLOYMENT SYNC");
    console.log("=".repeat(80) + "\n");

    // ========================================
    // Step 1: Initialize Clients
    // ========================================
    console.log("📋 Step 1: Initializing clients...\n");

    const airtableConfig = getAirtableConfig();
    const airtableClient = createAirtableClient(airtableConfig);

    let network: string = process.env.NETWORK || "";
    if (network != "testnet" && network != "mainnet") {
        throw new Error("Please provide correct NETWORK environment variable");
    }
    let tag: string = process.env.TAG || "testing";

    if (tag != "stbl-testnet") {
        console.log(`❌ Please cross verify tag name: ${tag}`);
        return;
    }
    const deploymentManager = new DeploymentManager(
        process.env.DEPLOYMENT_FILE_PATH || "./deployments.json"
    );

    // ========================================
    // Step 2: Read Data from Deployment File
    // ========================================
    console.log("📋 Step 2: Reading deployment data...\n");

    let deployedContracts: Record<string, ContractDeployment> =
        deploymentManager.getDeploymentsData(tag, network);
    // ========================================
    // Step 3: Read Existing Airtable Records
    // ========================================
    console.log("📋 Step 3: Reading Airtable records...\n");

    const airtableRecords = await airtableClient.listRecords();
    console.log(`  Found ${airtableRecords.length} existing records\n`);

    // ========================================
    // Step 4: Sync Logic with Nested Loops
    // ========================================
    console.log("📋 Step 4: Syncing deployments to Airtable...\n");
    console.log("=".repeat(80) + "\n");

    let totalProcessed = 0;
    let totalAdded = 0;
    let totalUpdated = 0;
    let totalSkipped = 0;
    let totalFailed = 0;

    // Outer loop: Iterate through each tag
    for (const [name, deployment] of Object.entries(deployedContracts)) {
        console.log(`\n🏷️  Processing Tag: ${tag}`);
        console.log("-".repeat(80));

        let contractAddress = deployment.address;
        let isPresent = false;
        // Prepare Airtable record data
        const recordFields: Record<string, any> = {
            "Contract Name": name,
            "Deployment Status": "Deployed",
            "Blockchain Network": "Stellar",
            "Deployment Date": new Date(deployment.lastUpdatedAt),
            "Contract Address": deployment.address,
            "Contract Creator": deployment.caller,
            "Network Type": network === "mainnet" ? "Mainnet" : "Testnet",
            "Network ID": getNetworkId(network),
            isProxy: "Implementation",
            Category: getCategoryForContract(name),
        };

        for (const record of airtableRecords) {
            if (record.fields["Contract Name"] != name) {
                continue;
            }
            if (record.fields["Contract Address"] != contractAddress) {
                continue;
            }
            isPresent = true;
            // ========================================
            // CHECK IF UPDATE NEEDED
            // ========================================
            const needsUpdate = checkIfNeedsUpdate(record.fields, recordFields);
            if (needsUpdate) {
                console.log(`     🔄 Updating existing record...`);

                await airtableClient.updateRecord(record.id || "", recordFields);

                console.log(`     ✅ Updated (ID: ${record.id})`);
                totalUpdated++;
            } else {
                console.log(`     ⏭️  No changes needed - skipping`);
                totalSkipped++;
            }
            break;
        }

        if (!isPresent) {
            // ========================================
            // CREATE NEW RECORD
            // ========================================
            console.log(`     ➕ Creating new record...`);
            const createResult = await airtableClient.createRecord(recordFields);
            console.log(`     ✅ Created (ID: ${createResult.id})`);
            totalAdded++;
        }
    }

    // ========================================
    // Step 5: Print Summary
    // ========================================
    console.log("\n\n" + "=".repeat(80));
    console.log("📊 SYNC SUMMARY");
    console.log("=".repeat(80));
    console.log(`Total Processed: ${totalProcessed}`);
    console.log(`Added: ${totalAdded} ✅`);
    console.log(`Updated: ${totalUpdated} 🔄`);
    console.log(`Skipped: ${totalSkipped} ⏭️`);
    console.log(`Failed: ${totalFailed} ❌`);
    console.log("=".repeat(80) + "\n");

    if (totalFailed > 0) {
        console.log("⚠️  Warning: Some records failed to sync");
        process.exit(1);
    } else {
        console.log("✅ All records synced successfully!\n");
        process.exit(0);
    }
}

// ============================================================================
// HELPER FUNCTIONS
// ============================================================================

/**
 * Get network ID based on network name
 */
function getNetworkId(network: string): string {
    const networkIds: Record<string, string> = {
        testnet: "Test SDF Network ; September 2015",
        futurenet: "Test SDF Future Network ; October 2022",
        mainnet: "Public Global Stellar Network ; September 2015",
    };
    return networkIds[network] || network;
}

/**
 * Get category for contract (customize based on your contracts)
 */
function getCategoryForContract(contractName: string): string {
    if (contractName.includes("RegisterContract")) {
        return "Core";
    }
    if (contractName.includes("CoreContract")) {
        return "Core";
    }
    if (contractName.includes("UsstToken")) {
        return "Core";
    }
    if (contractName.includes("YldToken")) {
        return "Core";
    }
    if (contractName.includes("Issuer")) {
        return "Asset";
    }
    if (contractName.includes("Oracle")) {
        return "Asset";
    }
    if (contractName.includes("YieldDistributor")) {
        return "Asset";
    }

    return "Ancilary";
}

/**
 * Check if Airtable record needs update
 */
function checkIfNeedsUpdate(existingFields: any, newFields: Record<string, any>): boolean {
    // Compare critical fields
    const criticalFields = [
        "Contract Address",
        "WASM Hash",
        "Contract Creator",
        "Deployment Status",
    ];

    for (const field of criticalFields) {
        if (existingFields[field] !== newFields[field]) {
            return true;
        }
    }

    // Compare dates (convert to timestamps for comparison)
    const existingDate = new Date(existingFields["Deployment Date"]).getTime();
    const newDate = new Date(newFields["Deployment Date"]).getTime();

    if (existingDate !== newDate) {
        return true;
    }

    return false;
}

// ============================================================================
// RUN
// ============================================================================

if (require.main === module) {
    syncAirTable().catch((error) => {
        console.error("Fatal error:", error);
        process.exit(1);
    });
}
