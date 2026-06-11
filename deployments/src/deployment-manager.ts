import * as fs from "fs";
import * as path from "path";
import * as readline from "readline";

// ============================================================================
// TYPE DEFINITIONS
// ============================================================================

interface ContractDeployment {
    address: string;
    lastUpdatedAt: string;
    wasmCodeHash: string;
    caller: string;
}

interface ContractsByName {
    [contractName: string]: ContractDeployment;
}

interface NetworkDeployments {
    [network: string]: ContractsByName;
}

interface TagDeployments {
    [tag: string]: NetworkDeployments;
}

interface DeploymentData {
    deployments: TagDeployments;
}

// ============================================================================
// DEPLOYMENT MANAGER CLASS
// ============================================================================

class DeploymentManager {
    private filePath: string;
    private data: DeploymentData;

    constructor(filePath: string = "./deployments.json") {
        this.filePath = path.resolve(filePath);
        this.data = this.loadDeployments();
    }

    /**
     * Load deployments from file
     */
    private loadDeployments(): DeploymentData {
        try {
            if (fs.existsSync(this.filePath)) {
                const fileContent = fs.readFileSync(this.filePath, "utf-8");
                const data = JSON.parse(fileContent);
                console.log(`📂 Loaded deployments from: ${this.filePath}\n`);
                return data;
            } else {
                console.log(`📝 No existing deployments file found. Creating new one.\n`);
                return { deployments: {} };
            }
        } catch (error) {
            console.error(`❌ Error loading deployments:`, error);
            return { deployments: {} };
        }
    }

    /**
     * Save deployments to file
     */
    private saveDeployments(): void {
        try {
            const dirPath = path.dirname(this.filePath);

            // Create directory if it doesn't exist
            if (!fs.existsSync(dirPath)) {
                fs.mkdirSync(dirPath, { recursive: true });
            }

            fs.writeFileSync(this.filePath, JSON.stringify(this.data, null, 2), "utf-8");
            console.log(`💾 Deployments saved to: ${this.filePath}\n`);
        } catch (error) {
            console.error(`❌ Error saving deployments:`, error);
            throw error;
        }
    }

    /**
     * Check if a deployment exists
     */
    hasDeployment(tag: string, network: string, contractName: string): boolean {
        return !!this.data.deployments[tag]?.[network]?.[contractName];
    }

    /**
     * Get a specific deployment
     */
    getDeployment(tag: string, network: string, contractName: string): ContractDeployment | null {
        return this.data.deployments[tag]?.[network]?.[contractName] || null;
    }

    /**
     * Get all deployments for a tag
     */
    getDeploymentsByTag(tag: string): NetworkDeployments | null {
        return this.data.deployments[tag] || null;
    }

    /**
     * Get all deployments for a network within a tag
     */
    getDeploymentsByNetwork(tag: string, network: string): ContractsByName | null {
        return this.data.deployments[tag]?.[network] || null;
    }

    getDeploymentsData(tag: string, network: string): Record<string, ContractDeployment> {
        let data: ContractsByName | null = this.getDeploymentsByNetwork(tag, network);
        if (data == null) {
            return {};
        }
        const records: Record<string, ContractDeployment> = data;
        return records;
    }

    /**
     * Get all tags
     */
    getAllTags(): string[] {
        return Object.keys(this.data.deployments);
    }

    /**
     * Get all networks for a tag
     */
    getNetworksForTag(tag: string): string[] {
        return Object.keys(this.data.deployments[tag] || {});
    }

    /**
     * Get all contract names for a tag and network
     */
    getContractNamesForNetwork(tag: string, network: string): string[] {
        return Object.keys(this.data.deployments[tag]?.[network] || {});
    }

    /**
     * Add or update a deployment (without confirmation)
     */
    private setDeploymentDirect(
        tag: string,
        network: string,
        contractName: string,
        deployment: ContractDeployment
    ): void {
        // Initialize nested structure if needed
        if (!this.data.deployments[tag]) {
            this.data.deployments[tag] = {};
        }
        if (!this.data.deployments[tag][network]) {
            this.data.deployments[tag][network] = {};
        }

        this.data.deployments[tag][network][contractName] = deployment;
        this.saveDeployments();
    }

    /**
     * Prompt user for confirmation
     */
    async promptConfirmation(message: string): Promise<boolean> {
        const rl = readline.createInterface({
            input: process.stdin,
            output: process.stdout,
        });

        return new Promise((resolve) => {
            rl.question(`${message} (yes/no): `, (answer) => {
                rl.close();
                resolve(answer.toLowerCase() === "yes" || answer.toLowerCase() === "y");
            });
        });
    }

    /**
     * Prompt for option selection
     */
    async selectOption(message: string): Promise<number> {
        const rl = readline.createInterface({
            input: process.stdin,
            output: process.stdout,
        });

        return new Promise((resolve) => {
            rl.question(`${message} (0,1..): `, (answer) => {
                rl.close();
                resolve(Number.parseInt(answer));
            });
        });
    }

    /**
     * Add or update a deployment with confirmation if exists
     */
    async addDeployment(
        tag: string,
        network: string,
        contractName: string,
        address: string,
        wasmCodeHash: string,
        caller: string,
        skipConfirmation: boolean = false
    ): Promise<boolean> {
        const exists = this.hasDeployment(tag, network, contractName);

        if (exists && !skipConfirmation) {
            const existing = this.getDeployment(tag, network, contractName)!;

            console.log("⚠️  Deployment already exists:");
            console.log(`📍 Tag: ${tag}`);
            console.log(`🌐 Network: ${network}`);
            console.log(`📋 Contract: ${contractName}`);
            console.log(`\nExisting deployment:`);
            console.log(`  Address: ${existing.address}`);
            console.log(`  WASM Hash: ${existing.wasmCodeHash}`);
            console.log(`  Caller: ${existing.caller}`);
            console.log(`  Last Updated: ${existing.lastUpdatedAt}`);
            console.log(`\nNew deployment:`);
            console.log(`  Address: ${address}`);
            console.log(`  WASM Hash: ${wasmCodeHash}`);
            console.log(`  Caller: ${caller}\n`);

            const confirmed = await this.promptConfirmation(
                "Do you want to update this deployment?"
            );

            if (!confirmed) {
                console.log("❌ Deployment update cancelled.\n");
                return false;
            }
        }

        const deployment: ContractDeployment = {
            address,
            wasmCodeHash,
            caller,
            lastUpdatedAt: new Date().toISOString(),
        };

        this.setDeploymentDirect(tag, network, contractName, deployment);

        if (exists) {
            console.log(`✅ Deployment updated successfully!\n`);
        } else {
            console.log(`✅ Deployment added successfully!\n`);
        }

        return true;
    }

    /**
     * Delete a specific deployment
     */
    async deleteDeployment(
        tag: string,
        network: string,
        contractName: string,
        skipConfirmation: boolean = false
    ): Promise<boolean> {
        if (!this.hasDeployment(tag, network, contractName)) {
            console.log(`❌ Deployment not found: ${tag}/${network}/${contractName}\n`);
            return false;
        }

        if (!skipConfirmation) {
            const confirmed = await this.promptConfirmation(
                `Are you sure you want to delete deployment: ${tag}/${network}/${contractName}?`
            );

            if (!confirmed) {
                console.log("❌ Deletion cancelled.\n");
                return false;
            }
        }

        delete this.data.deployments[tag][network][contractName];

        // Clean up empty objects
        if (Object.keys(this.data.deployments[tag][network]).length === 0) {
            delete this.data.deployments[tag][network];
        }
        if (Object.keys(this.data.deployments[tag]).length === 0) {
            delete this.data.deployments[tag];
        }

        this.saveDeployments();
        console.log(`✅ Deployment deleted successfully!\n`);
        return true;
    }

    /**
     * Delete all deployments for a tag
     */
    async deleteTag(tag: string, skipConfirmation: boolean = false): Promise<boolean> {
        if (!this.data.deployments[tag]) {
            console.log(`❌ Tag not found: ${tag}\n`);
            return false;
        }

        if (!skipConfirmation) {
            const confirmed = await this.promptConfirmation(
                `Are you sure you want to delete all deployments for tag: ${tag}?`
            );

            if (!confirmed) {
                console.log("❌ Deletion cancelled.\n");
                return false;
            }
        }

        delete this.data.deployments[tag];
        this.saveDeployments();
        console.log(`✅ Tag deleted successfully!\n`);
        return true;
    }

    /**
     * Display deployment information
     */
    displayDeployment(tag: string, network: string, contractName: string): void {
        const deployment = this.getDeployment(tag, network, contractName);

        if (!deployment) {
            console.log(`❌ Deployment not found: ${tag}/${network}/${contractName}\n`);
            return;
        }

        console.log("📋 Deployment Details:");
        console.log("=".repeat(60));
        console.log(`📍 Tag: ${tag}`);
        console.log(`🌐 Network: ${network}`);
        console.log(`📝 Contract Name: ${contractName}`);
        console.log(`📍 Address: ${deployment.address}`);
        console.log(`🔐 WASM Code Hash: ${deployment.wasmCodeHash}`);
        console.log(`👤 Caller: ${deployment.caller}`);
        console.log(`⏰ Last Updated: ${deployment.lastUpdatedAt}`);
        console.log("=".repeat(60) + "\n");
    }

    /**
     * Display all deployments
     */
    displayAllDeployments(): void {
        const tags = this.getAllTags();

        if (tags.length === 0) {
            console.log("📂 No deployments found.\n");
            return;
        }

        console.log("📂 All Deployments:");
        console.log("=".repeat(80));

        for (const tag of tags) {
            console.log(`\n📍 Tag: ${tag}`);
            const networks = this.getNetworksForTag(tag);

            for (const network of networks) {
                console.log(`  🌐 Network: ${network}`);
                const contracts = this.getContractNamesForNetwork(tag, network);

                for (const contractName of contracts) {
                    const deployment = this.getDeployment(tag, network, contractName)!;
                    console.log(`    📝 ${contractName}`);
                    console.log(`       Address: ${deployment.address}`);
                    console.log(`       WASM Hash: ${deployment.wasmCodeHash}`);
                    console.log(`       Caller: ${deployment.caller}`);
                    console.log(`       Updated: ${deployment.lastUpdatedAt}`);
                }
            }
        }

        console.log("\n" + "=".repeat(80) + "\n");
    }

    /**
     * Display deployments for a specific tag
     */
    displayTagDeployments(tag: string): void {
        const deployments = this.getDeploymentsByTag(tag);

        if (!deployments) {
            console.log(`❌ No deployments found for tag: ${tag}\n`);
            return;
        }

        console.log(`📍 Deployments for Tag: ${tag}`);
        console.log("=".repeat(80));

        const networks = Object.keys(deployments);
        for (const network of networks) {
            console.log(`\n🌐 Network: ${network}`);
            const contracts = Object.keys(deployments[network]);

            for (const contractName of contracts) {
                const deployment = deployments[network][contractName];
                console.log(`  📝 ${contractName}`);
                console.log(`     Address: ${deployment.address}`);
                console.log(`     WASM Hash: ${deployment.wasmCodeHash}`);
                console.log(`     Caller: ${deployment.caller}`);
                console.log(`     Updated: ${deployment.lastUpdatedAt}`);
            }
        }

        console.log("\n" + "=".repeat(80) + "\n");
    }

    /**
     * Export deployments to a specific file
     */
    exportToFile(outputPath: string): void {
        try {
            const fullPath = path.resolve(outputPath);
            fs.writeFileSync(fullPath, JSON.stringify(this.data, null, 2), "utf-8");
            console.log(`✅ Deployments exported to: ${fullPath}\n`);
        } catch (error) {
            console.error(`❌ Error exporting deployments:`, error);
            throw error;
        }
    }

    /**
     * Search deployments by contract address
     */
    searchByAddress(address: string): Array<{
        tag: string;
        network: string;
        contractName: string;
        deployment: ContractDeployment;
    }> {
        const results: Array<{
            tag: string;
            network: string;
            contractName: string;
            deployment: ContractDeployment;
        }> = [];

        for (const tag of this.getAllTags()) {
            for (const network of this.getNetworksForTag(tag)) {
                for (const contractName of this.getContractNamesForNetwork(tag, network)) {
                    const deployment = this.getDeployment(tag, network, contractName)!;
                    if (deployment.address === address) {
                        results.push({ tag, network, contractName, deployment });
                    }
                }
            }
        }

        return results;
    }

    /**
     * Get deployment statistics
     */
    getStatistics(): {
        totalTags: number;
        totalNetworks: number;
        totalContracts: number;
        deploymentsByTag: { [tag: string]: number };
    } {
        const stats = {
            totalTags: 0,
            totalNetworks: 0,
            totalContracts: 0,
            deploymentsByTag: {} as { [tag: string]: number },
        };

        const tags = this.getAllTags();
        stats.totalTags = tags.length;

        const networksSet = new Set<string>();

        for (const tag of tags) {
            let contractCount = 0;
            const networks = this.getNetworksForTag(tag);

            for (const network of networks) {
                networksSet.add(network);
                const contracts = this.getContractNamesForNetwork(tag, network);
                contractCount += contracts.length;
                stats.totalContracts += contracts.length;
            }

            stats.deploymentsByTag[tag] = contractCount;
        }

        stats.totalNetworks = networksSet.size;

        return stats;
    }
}

// ============================================================================
// USAGE EXAMPLES
// ============================================================================

async function testModule() {
    console.log("=".repeat(80));
    console.log("🚀 Deployment Manager - Examples");
    console.log("=".repeat(80) + "\n");

    // Initialize deployment manager
    const manager = new DeploymentManager("./test-deployments.json");

    // ========================================
    // EXAMPLE 1: Add a new deployment
    // ========================================
    console.log("📝 Example 1: Add New Deployment");
    console.log("-".repeat(80));

    await manager.addDeployment(
        "v1.0.0", // tag
        "testnet", // network
        "TokenContract", // contract name
        "CABC123...", // address
        "def456...", // wasm code hash
        "GXXX...", // caller
        true // skip confirmation (for demo)
    );

    // ========================================
    // EXAMPLE 2: Add multiple deployments
    // ========================================
    console.log("📝 Example 2: Add Multiple Deployments");
    console.log("-".repeat(80));

    await manager.addDeployment(
        "v1.0.0",
        "testnet",
        "StakingContract",
        "CDEF789...",
        "ghi012...",
        "GYYY...",
        true
    );

    await manager.addDeployment(
        "v1.0.0",
        "mainnet",
        "TokenContract",
        "CJKL345...",
        "mno678...",
        "GZZZ...",
        true
    );

    await manager.addDeployment(
        "v1.1.0",
        "testnet",
        "TokenContract",
        "CPQR901...",
        "stu234...",
        "GAAA...",
        true
    );

    // ========================================
    // EXAMPLE 3: Update existing deployment
    // ========================================
    console.log("📝 Example 3: Update Existing Deployment (with confirmation)");
    console.log("-".repeat(80));

    // This will prompt for confirmation since the deployment exists
    // await manager.addDeployment(
    //   "v1.0.0",
    //   "testnet",
    //   "TokenContract",
    //   "CNEW567...",
    //   "new890...",
    //   "GNEW...",
    //   false // will prompt for confirmation
    // );

    // ========================================
    // EXAMPLE 4: Read a specific deployment
    // ========================================
    console.log("📖 Example 4: Read Specific Deployment");
    console.log("-".repeat(80));

    const deployment = manager.getDeployment("v1.0.0", "testnet", "TokenContract");
    if (deployment) {
        console.log("Found deployment:");
        console.log(JSON.stringify(deployment, null, 2));
        console.log();
    }

    // ========================================
    // EXAMPLE 5: Check if deployment exists
    // ========================================
    console.log("📖 Example 5: Check if Deployment Exists");
    console.log("-".repeat(80));

    const exists = manager.hasDeployment("v1.0.0", "testnet", "TokenContract");
    console.log(`Deployment exists: ${exists}\n`);

    // ========================================
    // EXAMPLE 6: Get all tags
    // ========================================
    console.log("📖 Example 6: Get All Tags");
    console.log("-".repeat(80));

    const tags = manager.getAllTags();
    console.log("Available tags:", tags);
    console.log();

    // ========================================
    // EXAMPLE 7: Get deployments by tag
    // ========================================
    console.log("📖 Example 7: Get Deployments by Tag");
    console.log("-".repeat(80));

    const tagDeployments = manager.getDeploymentsByTag("v1.0.0");
    console.log("Deployments for v1.0.0:");
    console.log(JSON.stringify(tagDeployments, null, 2));
    console.log();

    // ========================================
    // EXAMPLE 8: Get networks for a tag
    // ========================================
    console.log("📖 Example 8: Get Networks for Tag");
    console.log("-".repeat(80));

    const networks = manager.getNetworksForTag("v1.0.0");
    console.log("Networks for v1.0.0:", networks);
    console.log();

    // ========================================
    // EXAMPLE 9: Get contract names for network
    // ========================================
    console.log("📖 Example 9: Get Contract Names");
    console.log("-".repeat(80));

    const contracts = manager.getContractNamesForNetwork("v1.0.0", "testnet");
    console.log("Contracts on v1.0.0/testnet:", contracts);
    console.log();

    // ========================================
    // EXAMPLE 10: Display specific deployment
    // ========================================
    console.log("📖 Example 10: Display Deployment Details");
    console.log("-".repeat(80));

    manager.displayDeployment("v1.0.0", "testnet", "TokenContract");

    // ========================================
    // EXAMPLE 11: Display tag deployments
    // ========================================
    console.log("📖 Example 11: Display Tag Deployments");
    console.log("-".repeat(80));

    manager.displayTagDeployments("v1.0.0");

    // ========================================
    // EXAMPLE 12: Display all deployments
    // ========================================
    console.log("📖 Example 12: Display All Deployments");
    console.log("-".repeat(80));

    manager.displayAllDeployments();

    // ========================================
    // EXAMPLE 13: Search by address
    // ========================================
    console.log("📖 Example 13: Search by Address");
    console.log("-".repeat(80));

    const searchResults = manager.searchByAddress("CABC123...");
    console.log("Search results:");
    console.log(JSON.stringify(searchResults, null, 2));
    console.log();

    // ========================================
    // EXAMPLE 14: Get statistics
    // ========================================
    console.log("📊 Example 14: Get Statistics");
    console.log("-".repeat(80));

    const stats = manager.getStatistics();
    console.log("Deployment Statistics:");
    console.log(JSON.stringify(stats, null, 2));
    console.log();

    // ========================================
    // EXAMPLE 15: Export to file
    // ========================================
    console.log("📤 Example 15: Export to File");
    console.log("-".repeat(80));

    manager.exportToFile("./test/test-deployments-backup.json");

    // ========================================
    // EXAMPLE 16: Delete a deployment
    // ========================================
    console.log("🗑️  Example 16: Delete Deployment");
    console.log("-".repeat(80));

    await manager.deleteDeployment("v1.0.0", "testnet", "StakingContract", false);

    // ========================================
    // EXAMPLE 17: Delete a tag
    // ========================================
    console.log("🗑️  Example 17: Delete Tag");
    console.log("-".repeat(80));

    await manager.deleteTag("v1.1.0", false);

    console.log("=".repeat(80));
    console.log("✅ All examples completed!");
    console.log("=".repeat(80));
}

// Run examples
if (require.main === module) {
    testModule().catch((error) => {
        console.error("Fatal error:", error);
        process.exit(1);
    });
}

export { DeploymentManager, ContractDeployment, DeploymentData };
