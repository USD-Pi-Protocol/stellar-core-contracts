// Types for Airtable operations
export interface AirtableRecord {
    id?: string;
    fields: Record<string, any>;
    createdTime?: string;
}

export interface AirtableConfig {
    apiKey: string | any;
    baseId: string | any;
    tableName: string | any;
}

// Types for list options
export interface ListRecordsOptions {
    filterByFormula?: string;
    maxRecords?: number;
    pageSize?: number;
    sort?: Array<{ field: string; direction: "asc" | "desc" }>;
    view?: string;
    fields?: string[];
}

export interface ListRecordsWithPaginationOptions extends ListRecordsOptions {
    offset?: string;
}

export interface PaginationResult {
    records: AirtableRecord[];
    offset?: string;
}

export interface DeleteResult {
    deleted: boolean;
    id: string;
}

/**
 * Interface for Airtable client operations
 */
export interface IAirtableClient {
    /**
     * Create a new record in Airtable
     * @param fields - The fields for the new record
     * @returns Promise<AirtableRecord> - The created record
     */
    createRecord(fields: Record<string, any>): Promise<AirtableRecord>;

    /**
     * Create multiple records in Airtable (batch create)
     * @param recordsData - Array of field objects for new records
     * @returns Promise<AirtableRecord[]> - Array of created records
     */
    createRecords(recordsData: Record<string, any>[]): Promise<AirtableRecord[]>;

    /**
     * Update a single record in Airtable
     * @param recordId - The ID of the record to update
     * @param fields - The fields to update
     * @returns Promise<AirtableRecord> - The updated record
     */
    updateRecord(recordId: string, fields: Record<string, any>): Promise<AirtableRecord>;

    /**
     * Update multiple records in Airtable (batch update)
     * @param updates - Array of records with id and fields to update
     * @returns Promise<AirtableRecord[]> - Array of updated records
     */
    updateRecords(
        updates: Array<{ id: string; fields: Record<string, any> }>
    ): Promise<AirtableRecord[]>;

    /**
     * Get a record by ID from Airtable
     * @param recordId - The ID of the record to retrieve
     * @returns Promise<AirtableRecord> - The retrieved record
     */
    getRecord(recordId: string): Promise<AirtableRecord>;

    /**
     * List all records from Airtable with optional filtering and sorting
     * @param options - Query options (filterByFormula, sort, etc.)
     * @returns Promise<AirtableRecord[]> - Array of records
     */
    listRecords(options?: ListRecordsOptions): Promise<AirtableRecord[]>;

    /**
     * List records with pagination support
     * @param options - Query options with offset for pagination
     * @returns Promise<{records: AirtableRecord[], offset?: string}> - Records with pagination info
     */
    listRecordsWithPagination(
        options?: ListRecordsWithPaginationOptions
    ): Promise<PaginationResult>;

    /**
     * Delete a record from Airtable
     * @param recordId - The ID of the record to delete
     * @returns Promise<{deleted: boolean, id: string}> - Deletion confirmation
     */
    deleteRecord(recordId: string): Promise<DeleteResult>;

    /**
     * Delete multiple records from Airtable
     * @param recordIds - Array of record IDs to delete
     * @returns Promise<Array<{deleted: boolean, id: string}>> - Array of deletion confirmations
     */
    deleteRecords(recordIds: string[]): Promise<DeleteResult[]>;
}
