import { MultiContractDeployer } from "../deploy/multi-contract-deploy";
import { DeploymentConfig } from "../deploy/contracts.configs";
import { DeploymentManager } from "../deployment-manager";

// ============================================================================
// TYPE DEFINITIONS
// ============================================================================

interface ValidationResult {
    check: string;
    contract: string;
    expected: any;
    actual: any;
    passed: boolean;
    error?: string;
}

interface ValidationReport {
    totalChecks: number;
    passed: number;
    failed: number;
    results: ValidationResult[];
    timestamp: string;
}

// ============================================================================
// VALIDATION CLASS
// ============================================================================

class ContractValidator {
    private deployer: MultiContractDeployer;
    private deploymentManager: DeploymentManager;
    private results: ValidationResult[] = [];
    private tag: string;
    private network: string;

    constructor(config: DeploymentConfig) {
        this.deployer = new MultiContractDeployer(config);
        this.deploymentManager = new DeploymentManager(
            config.deploymentsFilePath || "./deployments.json"
        );
        this.tag = config.tag;
        this.network = config.network;
    }

    /**
     * Add validation result
     */
    addResult(
        check: string,
        contract: string,
        expected: any,
        actual: any,
        passed: boolean,
        error?: string
    ): void {
        this.results.push({
            check,
            contract,
            expected,
            actual,
            passed,
            error,
        });

        const icon = passed ? "✅" : "❌";
        const status = passed ? "PASSED" : "FAILED";
        console.log(`${icon} ${check} [${contract}] - ${status}`);
        if (!passed && error) {
            console.log(`   Error: ${error}`);
        }
        if (!passed) {
            console.log(`   Expected: ${expected}`);
            console.log(`   Actual: ${actual}`);
        }
    }

    /**
     * Generate validation report
     */
    generateReport(): ValidationReport {
        const passed = this.results.filter((r) => r.passed).length;
        const failed = this.results.filter((r) => !r.passed).length;

        return {
            totalChecks: this.results.length,
            passed,
            failed,
            results: this.results,
            timestamp: new Date().toISOString(),
        };
    }

    /**
     * Print validation report
     */
    printReport(report: ValidationReport): void {
        console.log("\n" + "=".repeat(80));
        console.log("📊 VALIDATION REPORT");
        console.log("=".repeat(80));
        console.log(`Network: ${this.network}`);
        console.log(`Tag: ${this.tag}`);
        console.log(`Timestamp: ${report.timestamp}`);
        console.log(`Total Checks: ${report.totalChecks}`);
        console.log(`Passed: ${report.passed} ✅`);
        console.log(`Failed: ${report.failed} ❌`);
        console.log(`Success Rate: ${((report.passed / report.totalChecks) * 100).toFixed(2)}%`);
        console.log("=".repeat(80));

        if (report.failed > 0) {
            console.log("\n❌ FAILED CHECKS:");
            console.log("-".repeat(80));
            report.results
                .filter((r) => !r.passed)
                .forEach((result) => {
                    console.log(`\n• ${result.check} [${result.contract}]`);
                    console.log(`  Expected: ${result.expected}`);
                    console.log(`  Actual: ${result.actual}`);
                    if (result.error) {
                        console.log(`  Error: ${result.error}`);
                    }
                });
        }

        console.log("\n" + "=".repeat(80));
    }

    /**
     * Save report to file
     */
    saveReport(report: ValidationReport, outputPath: string = "./validation-report.json"): void {
        const fs = require("fs");
        fs.writeFileSync(outputPath, JSON.stringify(report, null, 2));
        console.log(`\n💾 Validation report saved to: ${outputPath}`);
    }
}

export { ContractValidator, ValidationResult, ValidationReport };
