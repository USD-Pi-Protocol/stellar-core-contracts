import Airtable from "airtable";
import {
    IAirtableClient,
    AirtableConfig,
    AirtableRecord,
    ListRecordsOptions,
    ListRecordsWithPaginationOptions,
    PaginationResult,
    DeleteResult,
} from "./types";

const AIRTABLE_API_KEY = process.env.AIRTABLE_API_KEY || "";
const AIRTABLE_BASE_ID = process.env.AIRTABLE_BASE_ID || "";
const AIRTABLE_CONTRACTS_TABLE_ID = process.env.AIRTABLE_CONTRACTS_TABLE_ID || "";
const AIRTABLE_ASSET_TABLE_ID = process.env.AIRTABLE_ASSET_TABLE_ID || "";
const AIRTABLE_CONFIG_TABLE_ID = process.env.AIRTABLE_CONFIG_TABLE_ID || "";

/**
 * Airtable client wrapper using the official Airtable library
 */
export class AirtableClient implements IAirtableClient {
    private base: Airtable.Base;
    private table: Airtable.Table<any>;
    private tableName: string;

    constructor(config: AirtableConfig) {
        // Configure Airtable with API key
        Airtable.configure({
            apiKey: config.apiKey,
        });

        this.base = Airtable.base(config.baseId);
        this.tableName = config.tableName;
        this.table = this.base(config.tableName);
    }

    /**
     * Create a new record in Airtable
     * @param fields - The fields for the new record
     * @returns Promise<AirtableRecord> - The created record
     */
    async createRecord(fields: Record<string, any>): Promise<AirtableRecord> {
        try {
            const record = await this.table.create(fields);
            return {
                id: record.id,
                fields: record.fields,
                createdTime: record.get("createdTime") as string,
            };
        } catch (error) {
            throw new Error(`Failed to create Airtable record: ${error}`);
        }
    }

    /**
     * Create multiple records in Airtable (batch create)
     * @param recordsData - Array of field objects for new records
     * @returns Promise<AirtableRecord[]> - Array of created records
     */
    async createRecords(recordsData: Record<string, any>[]): Promise<AirtableRecord[]> {
        try {
            const records = await this.table.create(recordsData);
            return records.map((record) => ({
                id: record.id,
                fields: record.fields,
                createdTime: record.get("createdTime") as string,
            }));
        } catch (error) {
            throw new Error(`Failed to create Airtable records: ${error}`);
        }
    }

    /**
     * Update a single record in Airtable
     * @param recordId - The ID of the record to update
     * @param fields - The fields to update
     * @returns Promise<AirtableRecord> - The updated record
     */
    async updateRecord(recordId: string, fields: Record<string, any>): Promise<AirtableRecord> {
        try {
            const record = await this.table.update(recordId, fields);
            return {
                id: record.id,
                fields: record.fields,
                createdTime: record.get("createdTime") as string,
            };
        } catch (error) {
            throw new Error(`Failed to update Airtable record: ${error}`);
        }
    }

    /**
     * Update multiple records in Airtable (batch update)
     * @param updates - Array of records with id and fields to update
     * @returns Promise<AirtableRecord[]> - Array of updated records
     */
    async updateRecords(
        updates: Array<{ id: string; fields: Record<string, any> }>
    ): Promise<AirtableRecord[]> {
        try {
            const records = await this.table.update(updates);
            return records.map((record) => ({
                id: record.id,
                fields: record.fields,
                createdTime: record.get("createdTime") as string,
            }));
        } catch (error) {
            throw new Error(`Failed to update Airtable records: ${error}`);
        }
    }

    /**
     * Get a record by ID from Airtable
     * @param recordId - The ID of the record to retrieve
     * @returns Promise<AirtableRecord> - The retrieved record
     */
    async getRecord(recordId: string): Promise<AirtableRecord> {
        try {
            const record = await this.table.find(recordId);
            return {
                id: record.id,
                fields: record.fields,
                createdTime: record.get("createdTime") as string,
            };
        } catch (error) {
            throw new Error(`Failed to get Airtable record: ${error}`);
        }
    }

    /**
     * List all records from Airtable with optional filtering and sorting
     * @param options - Query options (filterByFormula, sort, etc.)
     * @returns Promise<AirtableRecord[]> - Array of records
     */
    async listRecords(options?: ListRecordsOptions): Promise<AirtableRecord[]> {
        try {
            const records: AirtableRecord[] = [];

            const selectOptions: any = {};

            if (options?.filterByFormula) {
                selectOptions.filterByFormula = options.filterByFormula;
            }
            if (options?.maxRecords) {
                selectOptions.maxRecords = options.maxRecords;
            }
            if (options?.pageSize) {
                selectOptions.pageSize = options.pageSize;
            }
            if (options?.view) {
                selectOptions.view = options.view;
            }
            if (options?.fields) {
                selectOptions.fields = options.fields;
            }
            if (options?.sort) {
                selectOptions.sort = options.sort;
            }

            await this.table.select(selectOptions).eachPage((pageRecords, fetchNextPage) => {
                pageRecords.forEach((record) => {
                    records.push({
                        id: record.id,
                        fields: record.fields,
                        createdTime: record.get("createdTime") as string,
                    });
                });
                fetchNextPage();
            });

            return records;
        } catch (error) {
            throw new Error(`Failed to list Airtable records: ${error}`);
        }
    }

    /**
     * List records with pagination support
     * @param options - Query options with offset for pagination
     * @returns Promise<{records: AirtableRecord[], offset?: string}> - Records with pagination info
     */
    async listRecordsWithPagination(
        options?: ListRecordsWithPaginationOptions
    ): Promise<PaginationResult> {
        try {
            const selectOptions: any = {};

            if (options?.filterByFormula) {
                selectOptions.filterByFormula = options.filterByFormula;
            }
            if (options?.maxRecords) {
                selectOptions.maxRecords = options.maxRecords;
            }
            if (options?.pageSize) {
                selectOptions.pageSize = options.pageSize;
            }
            if (options?.view) {
                selectOptions.view = options.view;
            }
            if (options?.fields) {
                selectOptions.fields = options.fields;
            }
            if (options?.sort) {
                selectOptions.sort = options.sort;
            }
            if (options?.offset) {
                selectOptions.offset = options.offset;
            }

            const page = await this.table.select(selectOptions).firstPage();

            const records = page.map((record) => ({
                id: record.id,
                fields: record.fields,
                createdTime: record.get("createdTime") as string,
            }));

            // Get offset for next page if available
            const offset = (page as any)._offset;

            return {
                records,
                offset,
            };
        } catch (error) {
            throw new Error(`Failed to list Airtable records with pagination: ${error}`);
        }
    }

    /**
     * Delete a record from Airtable
     * @param recordId - The ID of the record to delete
     * @returns Promise<{deleted: boolean, id: string}> - Deletion confirmation
     */
    async deleteRecord(recordId: string): Promise<DeleteResult> {
        try {
            const deletedRecord = await this.table.destroy(recordId);
            return {
                deleted: true,
                id: deletedRecord.id,
            };
        } catch (error) {
            throw new Error(`Failed to delete Airtable record: ${error}`);
        }
    }

    /**
     * Delete multiple records from Airtable
     * @param recordIds - Array of record IDs to delete
     * @returns Promise<Array<{deleted: boolean, id: string}>> - Array of deletion confirmations
     */
    async deleteRecords(recordIds: string[]): Promise<DeleteResult[]> {
        try {
            const deletedRecords = await this.table.destroy(recordIds);
            return deletedRecords.map((record) => ({
                deleted: true,
                id: record.id,
            }));
        } catch (error) {
            throw new Error(`Failed to delete Airtable records: ${error}`);
        }
    }
}

/**
 * Utility function to create an Airtable client instance
 * @param config - Airtable configuration
 * @returns AirtableClient instance
 */
export function createAirtableClient(config: AirtableConfig): IAirtableClient {
    return new AirtableClient(config);
}

/**
 * Helper function to get Airtable configuration from environment variables
 * @returns AirtableConfig - Configuration object
 */
export const getAirtableConfig = (): AirtableConfig => {
    const apiKey = process.env.AIRTABLE_API_KEY || process.env.AIRTABLE_ACCESS_TOKEN;
    const baseId = process.env.AIRTABLE_BASE_ID;
    const tableName = process.env.AIRTABLE_TABLE_NAME;

    if (!apiKey || !baseId || !tableName) {
        throw new Error(
            "Missing required Airtable environment variables: AIRTABLE_API_KEY (or AIRTABLE_ACCESS_TOKEN), AIRTABLE_BASE_ID, AIRTABLE_TABLE_NAME"
        );
    }

    return {
        apiKey,
        baseId,
        tableName,
    };
};

/**
 * Update a record with error handling and logging
 * @param client - AirtableClient instance
 * @param recordId - Record ID to update
 * @param fields - Fields to update
 * @param logPrefix - Optional log prefix for debugging
 */
export async function updateRecordWithLogging(
    client: IAirtableClient,
    recordId: string,
    fields: Record<string, any>,
    logPrefix: string = "Airtable"
): Promise<AirtableRecord | null> {
    try {
        console.log(
            `${logPrefix}: Updating record ${recordId} with fields:`,
            JSON.stringify(fields, null, 2)
        );
        const updatedRecord = await client.updateRecord(recordId, fields);
        console.log(`${logPrefix}: Successfully updated record ${recordId}`);
        return updatedRecord;
    } catch (error) {
        console.error(`${logPrefix}: Failed to update record ${recordId}:`, error);
        return null;
    }
}

/**
 * Create a record with error handling and logging
 * @param client - AirtableClient instance
 * @param fields - Fields for the new record
 * @param logPrefix - Optional log prefix for debugging
 */
export async function createRecordWithLogging(
    client: IAirtableClient,
    fields: Record<string, any>,
    logPrefix: string = "Airtable"
): Promise<AirtableRecord | null> {
    try {
        console.log(`${logPrefix}: Creating record with fields:`, JSON.stringify(fields, null, 2));
        const createdRecord = await client.createRecord(fields);
        console.log(`${logPrefix}: Successfully created record ${createdRecord.id}`);
        return createdRecord;
    } catch (error) {
        console.error(`${logPrefix}: Failed to create record:`, error);
        return null;
    }
}

/**
 * List records with error handling and logging
 * @param client - AirtableClient instance
 * @param options - List options
 * @param logPrefix - Optional log prefix for debugging
 */
export async function listRecordsWithLogging(
    client: IAirtableClient,
    options?: ListRecordsOptions,
    logPrefix: string = "Airtable"
): Promise<AirtableRecord[]> {
    try {
        console.log(`${logPrefix}: Listing records with options:`, options);
        const records = await client.listRecords(options);
        console.log(`${logPrefix}: Successfully retrieved ${records.length} records`);
        return records;
    } catch (error) {
        console.error(`${logPrefix}: Failed to list records:`, error);
        return [];
    }
}

export async function registerToAirtable(record: AirtableRecord) {
    let config: AirtableConfig = {
        apiKey: AIRTABLE_API_KEY,
        baseId: AIRTABLE_BASE_ID,
        tableName: AIRTABLE_CONTRACTS_TABLE_ID,
    };
    let Airtable = new AirtableClient(config);

    await Airtable.createRecord(record.fields);
}

export async function fetchAssetDeta(assetName: string): Promise<AirtableRecord> {
    let config: AirtableConfig = {
        apiKey: AIRTABLE_API_KEY,
        baseId: AIRTABLE_BASE_ID,
        tableName: AIRTABLE_ASSET_TABLE_ID,
    };
    let Airtable = new AirtableClient(config);
    const records = await Airtable.listRecords({
        filterByFormula: `{Name} = '` + assetName + `'`,
    });

    return records[0];
}
