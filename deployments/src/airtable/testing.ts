import dotenv from "dotenv";
import { createAirtableClient, getAirtableConfig } from "./airtable";
import { AirtableRecord } from "./types";

// ============================================================================
// MAIN VALIDATION SCRIPT
// ============================================================================

async function main() {
    dotenv.config();

    console.log("=".repeat(80));
    console.log("🔍 Airtable SETUP VALIDATION");
    console.log("=".repeat(80) + "\n");

    const airtableConfig = getAirtableConfig();
    const airtableClient = createAirtableClient(airtableConfig);

    let records = await airtableClient.listRecords();

    console.log("📂 Loaded Airtable Records:", records.length);
    // for (let index = 0; index < records.length; index++) {
    //     console.log(`  Index: ${index}`);
    //     console.log(`  CreatedTime: ${records[index].createdTime}`);
    //     console.log(`  Fields: ${JSON.stringify(records[index].fields, null, 2)}`);
    //     console.log(`  RecordId: ${records[index].id}`);
    // }

    let recordFields: Record<string, any> = {
        "Contract Name": "Testing Airtable Flow",
        "Deployment Status": "Deployed",
        "Blockchain Network": "hre.network.name",
        "Deployment Date": new Date(Date.now()),
        "Contract Address": "args.address",
        "Contract Creator": "signer[0].address",
        "Network Type": "Testnet",
        "Network ID": "hre.network.config.chainId?.toString()",
        Category: "Ancilary",
        isProxy: "Implementation",
    };

    let result = await airtableClient.createRecord(recordFields);
    let recordId: string = result.id || "";
    let isRecordAdded = await airtableClient.getRecord(recordId);

    console.log("Record Added, See Details", JSON.stringify(isRecordAdded, null, 3));

    let recordFieldsToUpdate: Record<string, any> = {
        "Blockchain Network": "Stellar",
        "Deployment Date": new Date(Date.now()),
        "Network Type": "Testnet",
        "Network ID": "Test SDF Network ; September 2015",
    };
    let updateResult = await airtableClient.updateRecord(recordId, recordFieldsToUpdate);
    console.log("Record Updated", updateResult);
    let updateRecord = await airtableClient.getRecord(recordId);

    console.log("Record Updated, See Details", JSON.stringify(updateRecord, null, 3));

    let recordDeleteResult = await airtableClient.deleteRecord(recordId);
    console.log("Record Deleted", recordDeleteResult);
}

// ============================================================================
// RUN
// ============================================================================

if (require.main === module) {
    main().catch((error) => {
        console.error("Fatal error:", error);
        process.exit(1);
    });
}
