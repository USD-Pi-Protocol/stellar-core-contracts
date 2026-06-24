#!/bin/sh
set -eu

case "${SERVICE_ROLE:-api}" in
  ledger-indexer)
    exec npm run ledger-indexer -- "${@:-sync}"
    ;;
  event-indexer)
    exec npm run indexer -- "${@:-sync}"
    ;;
  maintenance-runner)
    if [ "$#" -eq 0 ]; then exec npm run scheduler; fi
    exec npm run maintenance -- "$@"
    ;;
  migrate)
    exec npm run migrate
    ;;
  api)
    exec npm run api
    ;;
  *)
    echo "Unknown SERVICE_ROLE: ${SERVICE_ROLE}" >&2
    exit 2
    ;;
esac
