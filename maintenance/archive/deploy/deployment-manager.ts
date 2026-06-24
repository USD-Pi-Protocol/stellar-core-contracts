import * as fs from 'fs';

export interface Deployment {
    address: string;
    timestamp: string;
    contractName: string;
}

export class DeploymentManager {
    private filePath: string;

    constructor(filePath: string) {
        this.filePath = filePath;
    }

    getDeployment(tag: string, network: string, contractName: string): Deployment | undefined {
        if (!fs.existsSync(this.filePath)) return undefined;
        
        const data = JSON.parse(fs.readFileSync(this.filePath, 'utf8'));
        // Check if top level is 'deployments' or directly the tag
        const deployments = data.deployments || data;
        return deployments[tag]?.[network]?.[contractName];
    }

    getAllContracts(tag: string, network: string): string[] {
        if (!fs.existsSync(this.filePath)) return [];
        
        const data = JSON.parse(fs.readFileSync(this.filePath, 'utf8'));
        const deployments = data.deployments || data;
        const netDeployments = deployments[tag]?.[network];
        
        if (!netDeployments) return [];
        return Object.keys(netDeployments);
    }

    saveDeployment(tag: string, network: string, contractName: string, address: string) {
        let data: any = {};
        if (fs.existsSync(this.filePath)) {
            data = JSON.parse(fs.readFileSync(this.filePath, 'utf8'));
        }

        if (!data[tag]) data[tag] = {};
        if (!data[tag][network]) data[tag][network] = {};

        data[tag][network][contractName] = {
            address,
            timestamp: new Date().toISOString(),
            contractName
        };

        fs.writeFileSync(this.filePath, JSON.stringify(data, null, 2));
    }
}
