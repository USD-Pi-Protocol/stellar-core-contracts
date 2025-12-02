ALICE=$(stellar keys public-key alice)

BOB=$(stellar keys public-key bob)
action=${1}


contract="CCDQPK6ZM4JV2ZZTBZ72JHF2INGUVTTP54O53QMAJCMUCUTD43JVENXC"

stellar contract invoke \
    --id $contract \
    --source-account bob \
    --network testnet \
    -- \
    has_role \
    --caller $BOB \
    --role "RANDOM1"
