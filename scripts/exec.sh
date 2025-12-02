sh ./scripts/build.sh

ALICE=$(stellar keys public-key alice)

action=${1}


wasmFile="./wasm32v1-none/release/pauser.wasm"
if [ "$action" == "upload" ]; then

    stellar contract upload \
        --wasm ${wasmFile} \
        --network testnet \
        --source-account alice

elif [ "$action" == "deploy" ]; then
    stellar contract deploy \
        --wasm-hash e2aec1c666d321a4dea6267250a76e12c6faa4fa95b073fdc6e547df952ebaa9 \
        --source-account alice \
        --network testnet \
        --alias test_pause \
        -- \
        --caller $ALICE
    
elif [ "$action" == "uploadAndDeloy" ]; then
    stellar contract deploy \
        --wasm ${wasmFile} \
        --source-account alice \
        --network testnet \
        --alias hello_world \
        -- \
        --caller GABE6NH6YU2TQWQGKPHBQ52F5YTT5LZCML6OSK7FTE4Q2BXI3D4KGCLL

elif [ "$action" == "upgrade" ]; then
    newWasm="01422c83f9b3f8ac649a89efc2fa4414eece4ac64442c53ab248b9f14ed427a6"
    stellar contract invoke \
        --id CAVL4NA4BLQVLRGYB5COAYFLOFS6VLNJKB43EZLWY5O3UM6BVRWXR2FY \
        --source-account bob \
        --network testnet \
        -- \
        upgrade \
        --new_wasm_hash $newWasm
        

else
    echo "Please Provide Correct Action name"
fi


