.PHONY: build up-db migrate resolve-deployments import-snapshot backfill up ps clean logs-indexer logs-api logs-events maint-plan maint-audit maint-apply maint-verify help

# Default network for maintenance runner commands
NETWORK ?= testnet

help:
	@echo "Available commands:"
	@echo "  make build               - Build the docker images"
	@echo "  make up-db               - Start just the postgres database"
	@echo "  make migrate             - Run database migrations"
	@echo "  make resolve-deployments - Discover configured deployments"
	@echo "  make import-snapshot     - Import the supplied snapshot"
	@echo "  make backfill LEDGER=X   - Backfill authoritative ledger metadata from LEDGER"
	@echo "  make up                  - Start all long-running services"
	@echo "  make ps                  - Show running containers"
	@echo "  make dbshell             - Access the PostgreSQL database shell"
	@echo "  make clean               - Stop containers and permanently delete database volumes"
	@echo "  make logs-indexer        - Tail ledger-indexer logs"
	@echo "  make logs-api            - Tail maintenance-api logs"
	@echo "  make logs-events         - Tail event-indexer logs"
	@echo "  make maint-plan          - Run a read-only maintenance plan"
	@echo "  make maint-audit         - Create a maintenance audit"
	@echo "  make maint-apply AUDIT_ID=X - Apply maintenance using an audit run ID"
	@echo "  make maint-verify APPLY_ID=X - Verify an applied maintenance run"

build:
	docker compose build

up-db:
	docker compose up -d postgres

dbshell:
	docker compose exec postgres psql -U stbl -d stbl_maintenance

migrate:
	docker compose run --rm migrate

resolve-deployments:
	docker compose run --rm ledger-indexer resolve-deployments --network $(NETWORK)

import-snapshot:
	docker compose run --rm ledger-indexer import-snapshot

backfill:
	@if [ -z "$(LEDGER)" ]; then echo "Error: LEDGER is required. Usage: make backfill LEDGER=3237687"; exit 1; fi
	docker compose run --rm ledger-indexer backfill --from-ledger $(LEDGER) --network $(NETWORK)

up:
	docker compose up -d

ps:
	docker compose ps

clean:
	@echo "WARNING: This will permanently delete your indexed database!"
	docker compose down -v

logs-indexer:
	docker compose logs -f --tail=100 ledger-indexer

logs-api:
	docker compose logs -f --tail=100 maintenance-api

logs-events:
	docker compose logs -f --tail=100 event-indexer

maint-plan:
	docker compose run --rm maintenance-runner plan --network $(NETWORK)

maint-audit:
	docker compose run --rm maintenance-runner audit --network $(NETWORK)

maint-apply:
	@if [ -z "$(AUDIT_ID)" ]; then echo "Error: AUDIT_ID is required. Usage: make maint-apply AUDIT_ID=123"; exit 1; fi
	docker compose run --rm maintenance-runner apply --audit-run $(AUDIT_ID) --network $(NETWORK)

maint-verify:
	@if [ -z "$(APPLY_ID)" ]; then echo "Error: APPLY_ID is required. Usage: make maint-verify APPLY_ID=123"; exit 1; fi
	docker compose run --rm maintenance-runner verify --maintenance-run $(APPLY_ID) --network $(NETWORK)
