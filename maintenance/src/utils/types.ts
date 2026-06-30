export type StorageKind = "instance" | "wasm" | "persistent";
export type AuditStatus = "safe" | "needs_extension" | "archived" | "missing" | "error";
export type LifecycleStatus = "live" | "archived" | "deleted";
export type Provenance = "snapshot" | "event" | "ledger_meta" | "discovery";

export interface IndexedKey {
    id: string;
    contractId: string;
    contractName: string;
    storageKind: StorageKind;
    keyType: string;
    ledgerKeyXdr: string;
    nativeKey: Record<string, unknown>;
    active: boolean;
    historicallyImportant: boolean;
    lifecycleStatus: LifecycleStatus;
    provenance: Provenance;
}

export interface KeyObservation {
    keyId: string;
    status: AuditStatus;
    liveUntilLedger: number | null;
    remainingLedgers: number | null;
    error?: string;
}
