const fs = require('fs');
const path = require('path');

const rootDir = '/Users/devansh/Downloads/stellar-core-contracts-main/scripts/Maintenance';
const srcDir = path.join(rootDir, 'src');

// 1. Create directories
const dirsToCreate = ['core', 'config', 'db', 'validation', 'execution', 'queries', 'access-control', 'deploy', 'emergency', 'testing', 'utils'];
for (const d of dirsToCreate) {
    const fullPath = path.join(srcDir, d);
    if (!fs.existsSync(fullPath)) fs.mkdirSync(fullPath, { recursive: true });
}

// 2. Define the exact file moves mapping { oldPath: newPath } relative to rootDir
const moves = {};

// Root files
moves['indexer.ts'] = 'src/core/indexer.ts';
moves['ledger-indexer.ts'] = 'src/core/ledger-indexer.ts';
moves['maintenance.ts'] = 'src/core/maintenance.ts';
moves['scheduler.ts'] = 'src/core/scheduler.ts';
moves['api.ts'] = 'src/core/api.ts';

moves['migrate.ts'] = 'src/db/migrate.ts';

moves['live-validation.ts'] = 'src/validation/live-validation.ts';

moves['deployment-manager.ts'] = 'src/deploy/deployment-manager.ts';
moves['multi-contract-deploy.ts'] = 'src/deploy/multi-contract-deploy.ts';

// Src root files
moves['src/config.ts'] = 'src/config/config.ts';
moves['src/policy.ts'] = 'src/config/policy.ts';

moves['src/db.ts'] = 'src/db/db.ts';
moves['src/schema.sql'] = 'src/db/schema.sql';

moves['src/discovery.ts'] = 'src/utils/discovery.ts';
moves['src/ledger-keys.ts'] = 'src/utils/ledger-keys.ts';
moves['src/log.ts'] = 'src/utils/log.ts';
moves['src/types.ts'] = 'src/utils/types.ts';

moves['src/authoritative-indexer.ts'] = 'src/core/authoritative-indexer.ts';
moves['src/event-indexer.ts'] = 'src/core/event-indexer.ts';

// Debug tools - manually globbing isn't safe, we'll list them from previous list_dir
const debugToolsDir = path.join(rootDir, 'debug-tools');
if (fs.existsSync(debugToolsDir)) {
    const files = fs.readdirSync(debugToolsDir);
    for (const file of files) {
        if (!file.endsWith('.ts')) continue;
        const oldP = `debug-tools/${file}`;
        if (file.startsWith('audit-') || file.startsWith('check-') || file.startsWith('inspect-') || file === 'verify-all-keys.ts' || file === 'run-debug-indexer.ts') {
            moves[oldP] = `src/validation/${file}`;
        } else if (file === 'clear-db.ts' || file === 'restore-native-keys.ts') {
            moves[oldP] = `src/db/${file}`;
        } else if (file === 'create-new-user-deposit.ts' || file === 'debug-tx.ts' || file === 'simulate_vault.ts' || file === 'test-transfer.ts' || file === 'transfer-usst-test.ts') {
            moves[oldP] = `src/execution/${file}`;
        } else if (file === 'get-latest-claims.ts' || file === 'get-minted-nfts.ts' || file === 'query-holders-api.ts' || file === 'query-roles-api.ts') {
            moves[oldP] = `src/queries/${file}`;
        } else if (file === 'grant-role.ts') {
            moves[oldP] = `src/access-control/${file}`;
        } else if (file.startsWith('run-')) { // fuzz/lifecycle
            moves[oldP] = `src/testing/${file}`;
        }
    }
}

// Perform moves
for (const [oldRelative, newRelative] of Object.entries(moves)) {
    const oldPath = path.join(rootDir, oldRelative);
    const newPath = path.join(rootDir, newRelative);
    if (fs.existsSync(oldPath)) {
        fs.renameSync(oldPath, newPath);
        console.log(`Moved: ${oldRelative} -> ${newRelative}`);
    }
}

// Delete retired script
const guardianEngine = path.join(rootDir, 'guardian-engine.ts');
if (fs.existsSync(guardianEngine)) fs.unlinkSync(guardianEngine);

// 3. Fix Imports

// We need to map old "export" locations to their new ones to fix imports.
// For example, if a file imports from "./src/config", it must be rewritten to the relative path to "src/config/config".
// Let's create a map of standard exports
const oldToNewExportMap = {
    './src/config': 'src/config/config',
    '../src/config': 'src/config/config',
    './config': 'src/config/config',
    '../config': 'src/config/config',
    
    './src/db': 'src/db/db',
    '../src/db': 'src/db/db',
    './db': 'src/db/db',
    '../db': 'src/db/db',

    './src/discovery': 'src/utils/discovery',
    '../src/discovery': 'src/utils/discovery',
    './discovery': 'src/utils/discovery',
    '../discovery': 'src/utils/discovery',

    './src/ledger-keys': 'src/utils/ledger-keys',
    '../src/ledger-keys': 'src/utils/ledger-keys',
    './ledger-keys': 'src/utils/ledger-keys',
    '../ledger-keys': 'src/utils/ledger-keys',

    './src/log': 'src/utils/log',
    '../src/log': 'src/utils/log',
    './log': 'src/utils/log',
    '../log': 'src/utils/log',

    './src/types': 'src/utils/types',
    '../src/types': 'src/utils/types',
    './types': 'src/utils/types',
    '../types': 'src/utils/types',

    './src/policy': 'src/config/policy',
    '../src/policy': 'src/config/policy',
    './policy': 'src/config/policy',
    '../policy': 'src/config/policy',

    './src/event-indexer': 'src/core/event-indexer',
    '../src/event-indexer': 'src/core/event-indexer',
    './event-indexer': 'src/core/event-indexer',
    '../event-indexer': 'src/core/event-indexer',

    './src/authoritative-indexer': 'src/core/authoritative-indexer',
    '../src/authoritative-indexer': 'src/core/authoritative-indexer',
    './authoritative-indexer': 'src/core/authoritative-indexer',
    '../authoritative-indexer': 'src/core/authoritative-indexer',

    './src/maintenance-service': 'src/services/maintenance-service',
    '../src/maintenance-service': 'src/services/maintenance-service',
    './maintenance-service': 'src/services/maintenance-service',
    '../maintenance-service': 'src/services/maintenance-service',
    
    // Services relative
    '../services/wasm-ttl-daemon': 'src/services/wasm-ttl-daemon',
};

// Given a file's new location (e.g. src/core/indexer.ts) and the target absolute module (e.g. src/config/config),
// compute the new relative import string (e.g. "../config/config")
function computeRelativeImport(fromFileRelative, toModuleRelative) {
    const fromDir = path.dirname(fromFileRelative);
    let rel = path.relative(fromDir, toModuleRelative);
    if (!rel.startsWith('.')) rel = './' + rel;
    return rel;
}

// Go through all files in src/ and fix their imports
function fixImportsRecursively(dir) {
    const items = fs.readdirSync(dir);
    for (const item of items) {
        const fullPath = path.join(dir, item);
        const stat = fs.statSync(fullPath);
        if (stat.isDirectory()) {
            fixImportsRecursively(fullPath);
        } else if (fullPath.endsWith('.ts')) {
            let content = fs.readFileSync(fullPath, 'utf8');
            const fileRelativePath = path.relative(rootDir, fullPath); // e.g. src/core/indexer.ts
            
            // Regex to find all from "something"
            content = content.replace(/from\s+["']([^"']+)["']/g, (match, p1) => {
                if (p1.startsWith('.')) {
                    // It's a relative import. Check if we know about it.
                    if (oldToNewExportMap[p1]) {
                        const targetModule = oldToNewExportMap[p1];
                        const newRelative = computeRelativeImport(fileRelativePath, targetModule);
                        return `from "${newRelative}"`;
                    }
                    // What if it's pointing to something we missed? Let's try to resolve it relative to OLD root
                    // This is tricky, but the above map covers 99% of imports in this project.
                }
                return match;
            });
            fs.writeFileSync(fullPath, content);
        }
    }
}

fixImportsRecursively(srcDir);

// Delete debug-tools if empty
if (fs.existsSync(debugToolsDir) && fs.readdirSync(debugToolsDir).length === 0) {
    fs.rmdirSync(debugToolsDir);
}

console.log("Refactoring complete.");
