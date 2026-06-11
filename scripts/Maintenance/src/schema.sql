CREATE TABLE IF NOT EXISTS contracts (
    id BIGSERIAL PRIMARY KEY,
    network TEXT NOT NULL,
    contract_id TEXT NOT NULL,
    name TEXT NOT NULL,
    source TEXT NOT NULL,
    deployment_ledger BIGINT,
    active BOOLEAN NOT NULL DEFAULT TRUE,
    last_observed_ledger BIGINT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (network, contract_id)
);

CREATE TABLE IF NOT EXISTS indexed_accounts (
    id BIGSERIAL PRIMARY KEY,
    network TEXT NOT NULL,
    account_id TEXT NOT NULL,
    first_observed_ledger BIGINT,
    last_observed_ledger BIGINT,
    UNIQUE (network, account_id)
);

CREATE TABLE IF NOT EXISTS storage_keys (
    id UUID PRIMARY KEY,
    network TEXT NOT NULL,
    contract_id TEXT NOT NULL,
    contract_name TEXT NOT NULL,
    storage_kind TEXT NOT NULL CHECK (storage_kind IN ('instance', 'wasm', 'persistent')),
    key_type TEXT NOT NULL,
    native_key JSONB NOT NULL DEFAULT '{}'::jsonb,
    ledger_key_xdr TEXT NOT NULL,
    active BOOLEAN NOT NULL DEFAULT TRUE,
    historically_important BOOLEAN NOT NULL DEFAULT TRUE,
    first_observed_ledger BIGINT,
    last_observed_ledger BIGINT,
    last_live_until_ledger BIGINT,
    archival_status TEXT,
    lifecycle_status TEXT NOT NULL DEFAULT 'live' CHECK (lifecycle_status IN ('live', 'archived', 'deleted')),
    provenance TEXT NOT NULL DEFAULT 'event' CHECK (provenance IN ('snapshot', 'event', 'ledger_meta', 'discovery')),
    ledger_entry_xdr TEXT,
    decoded_value JSONB,
    created_ledger BIGINT,
    archived_ledger BIGINT,
    restored_ledger BIGINT,
    deleted_ledger BIGINT,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (network, contract_id, ledger_key_xdr)
);
ALTER TABLE storage_keys ADD COLUMN IF NOT EXISTS lifecycle_status TEXT NOT NULL DEFAULT 'live';
ALTER TABLE storage_keys ADD COLUMN IF NOT EXISTS provenance TEXT NOT NULL DEFAULT 'event';
ALTER TABLE storage_keys ADD COLUMN IF NOT EXISTS ledger_entry_xdr TEXT;
ALTER TABLE storage_keys ADD COLUMN IF NOT EXISTS decoded_value JSONB;
ALTER TABLE storage_keys ADD COLUMN IF NOT EXISTS created_ledger BIGINT;
ALTER TABLE storage_keys ADD COLUMN IF NOT EXISTS archived_ledger BIGINT;
ALTER TABLE storage_keys ADD COLUMN IF NOT EXISTS restored_ledger BIGINT;
ALTER TABLE storage_keys ADD COLUMN IF NOT EXISTS deleted_ledger BIGINT;
CREATE INDEX IF NOT EXISTS storage_keys_audit_idx
    ON storage_keys (network, active, historically_important, storage_kind);

CREATE TABLE IF NOT EXISTS storage_key_changes (
    network TEXT NOT NULL,
    ledger BIGINT NOT NULL,
    ledger_key_xdr TEXT NOT NULL,
    contract_id TEXT NOT NULL,
    change_type TEXT NOT NULL CHECK (change_type IN ('live', 'archived', 'deleted')),
    ledger_entry_xdr TEXT,
    decoded_value JSONB,
    observed_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (network, ledger, ledger_key_xdr)
);

CREATE TABLE IF NOT EXISTS ledger_ingestion (
    network TEXT PRIMARY KEY,
    earliest_required_ledger BIGINT,
    last_processed_ledger BIGINT,
    latest_network_ledger BIGINT,
    historical_replay_complete BOOLEAN NOT NULL DEFAULT FALSE,
    unresolved_errors INTEGER NOT NULL DEFAULT 0,
    last_error TEXT,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
ALTER TABLE ledger_ingestion ADD COLUMN IF NOT EXISTS last_error TEXT;

CREATE TABLE IF NOT EXISTS ledger_gaps (
    network TEXT NOT NULL,
    from_ledger BIGINT NOT NULL,
    to_ledger BIGINT NOT NULL,
    resolved BOOLEAN NOT NULL DEFAULT FALSE,
    reason TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (network, from_ledger, to_ledger)
);

CREATE TABLE IF NOT EXISTS event_checkpoints (
    network TEXT NOT NULL,
    stream TEXT NOT NULL,
    ledger BIGINT NOT NULL,
    cursor TEXT,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (network, stream)
);

CREATE TABLE IF NOT EXISTS event_stream_assignments (
    network TEXT NOT NULL,
    contract_id TEXT NOT NULL,
    stream_number INTEGER NOT NULL CHECK (stream_number >= 0),
    assigned_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (network, contract_id),
    FOREIGN KEY (network, contract_id) REFERENCES contracts(network, contract_id)
);
CREATE INDEX IF NOT EXISTS event_stream_assignments_stream_idx
    ON event_stream_assignments (network, stream_number, contract_id);

CREATE TABLE IF NOT EXISTS event_contract_backfills (
    network TEXT NOT NULL,
    contract_id TEXT NOT NULL,
    start_ledger BIGINT NOT NULL,
    target_ledger BIGINT NOT NULL,
    ledger BIGINT NOT NULL,
    cursor TEXT,
    status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'running', 'completed', 'failed')),
    error TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    completed_at TIMESTAMPTZ,
    PRIMARY KEY (network, contract_id),
    FOREIGN KEY (network, contract_id) REFERENCES contracts(network, contract_id)
);
CREATE INDEX IF NOT EXISTS event_contract_backfills_status_idx
    ON event_contract_backfills (network, status, updated_at);

CREATE TABLE IF NOT EXISTS processed_events (
    network TEXT NOT NULL,
    event_id TEXT NOT NULL,
    ledger BIGINT NOT NULL,
    transaction_hash TEXT NOT NULL,
    operation_index INTEGER NOT NULL,
    event_type TEXT NOT NULL,
    contract_id TEXT,
    payload JSONB NOT NULL,
    processed_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (network, event_id)
);
CREATE INDEX IF NOT EXISTS processed_events_contract_ledger_idx
    ON processed_events (network, contract_id, ledger DESC);
CREATE INDEX IF NOT EXISTS processed_events_transaction_idx
    ON processed_events (network, transaction_hash);
CREATE INDEX IF NOT EXISTS processed_events_type_ledger_idx
    ON processed_events (network, event_type, ledger DESC);
CREATE INDEX IF NOT EXISTS processed_events_ledger_idx
    ON processed_events (network, ledger DESC);

CREATE TABLE IF NOT EXISTS maintenance_runs (
    id UUID PRIMARY KEY,
    network TEXT NOT NULL,
    mode TEXT NOT NULL CHECK (mode IN ('audit', 'apply', 'verify')),
    parent_run_id UUID,
    status TEXT NOT NULL,
    latest_ledger BIGINT,
    summary JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    completed_at TIMESTAMPTZ
);

CREATE TABLE IF NOT EXISTS maintenance_items (
    run_id UUID NOT NULL REFERENCES maintenance_runs(id),
    storage_key_id UUID NOT NULL REFERENCES storage_keys(id),
    audit_status TEXT NOT NULL,
    live_until_ledger BIGINT,
    remaining_ledgers BIGINT,
    action TEXT,
    action_status TEXT,
    transaction_hash TEXT,
    error TEXT,
    verified_live_until_ledger BIGINT,
    PRIMARY KEY (run_id, storage_key_id)
);
