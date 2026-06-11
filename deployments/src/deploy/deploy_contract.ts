import { loadConfig } from "../config/index";
import { createRpc } from "../utils/rpc";
import { loadKeypair } from "../utils/signer";
import { Address, Contract, Operation, StrKey } from "@stellar/stellar-sdk";
import {
    Keypair,
    TransactionBuilder,
    Networks,
    BASE_FEE,
    xdr,
    Soroban,
    rpc,
} from "@stellar/stellar-sdk";
import crypto from "crypto";
import fs from "fs";

async function uploadWasm(networkArg: string): Promise<Buffer> {
    console.log("📤 Uploading WASM to network...");

    const config = loadConfig(networkArg);
    const server: rpc.Server = createRpc(config.rpcUrl);
    const keypair: Keypair = loadKeypair(config.sourceSecret);

    const account = await server.getAccount(keypair.publicKey());

    console.log("Caller: ", keypair.publicKey());
    let deployer = Address.fromString(keypair.publicKey());

    const wasmBuffer = fs.readFileSync(
        "../stellar-core-contracts/wasm32v1-none/release/register.wasm"
    );

    const transaction = new TransactionBuilder(account, {
        fee: BASE_FEE,
        networkPassphrase: Networks.TESTNET,
    })
        .addOperation(Operation.uploadContractWasm({ wasm: wasmBuffer }))
        .setTimeout(30)
        .build();

    const simulateResponse = await server.simulateTransaction(transaction);

    if (rpc.Api.isSimulationError(simulateResponse)) {
        throw new Error(`Simulation failed: ${JSON.stringify(simulateResponse)}`);
    }

    const preparedTransaction = rpc.assembleTransaction(transaction, simulateResponse).build();

    preparedTransaction.sign(keypair);

    const sendResponse = await server.sendTransaction(preparedTransaction);

    if (sendResponse.status === "PENDING") {
        console.log("⏳ Waiting for transaction confirmation...");
        let getResponse = await server.getTransaction(sendResponse.hash);

        while (getResponse.status === rpc.Api.GetTransactionStatus.NOT_FOUND) {
            await new Promise((resolve) => setTimeout(resolve, 1000));
            getResponse = await server.getTransaction(sendResponse.hash);
        }

        if (getResponse.status === rpc.Api.GetTransactionStatus.SUCCESS) {
            const wasmHash = getResponse.returnValue!;
            const wasmHashBuffer = Buffer.from(wasmHash.value() as Uint8Array);

            console.log(`✅ WASM uploaded successfully!`);
            console.log(`📝 WASM Hash: ${wasmHashBuffer.toString("hex")}\n`);

            return wasmHashBuffer;
        } else {
            throw new Error(`Transaction failed: ${JSON.stringify(getResponse)}`);
        }
    } else {
        throw new Error(`Failed to send transaction: ${sendResponse.errorResult}`);
    }
}

async function main() {
    console.log("Inside Script");
    const networkArg = process.argv[2];
    if (!networkArg) {
        console.log("Usage: deploy-core <env>");
        process.exit(1);
    }
    console.log("Inside Script, Env =>", networkArg);

    const config = loadConfig(networkArg);
    const server: rpc.Server = createRpc(config.rpcUrl);
    const keypair: Keypair = loadKeypair(config.sourceSecret);

    const account = await server.getAccount(keypair.publicKey());

    console.log("Caller: ", keypair.publicKey());
    let deployer = Address.fromString(keypair.publicKey());
    let yld: Address = Address.fromString(
        "CCLTA4WK7BT5NQS34QTSX345YYNCTSITP564QR2JOKZEHBBACNS3VEN6"
    );
    let usst: Address = Address.fromString(
        "CATCEYZOJEICKMJZYQ5KDXUDQUAXFI7PI7MZCEFFSUABVZCYRD54LDRW"
    );
    const salt = crypto.randomBytes(32);
    const wasmBuffer = fs.readFileSync(
        "../stellar-core-contracts/wasm32v1-none/release/register.wasm"
    );
    const wasmHash = crypto.createHash("sha256").update(wasmBuffer).digest("hex");
    let wasmHashBuffer = await uploadWasm(networkArg);
    console.log(wasmHashBuffer, wasmHashBuffer.toString("hex"));
    // env: Env, caller: Address, registry: Address
    let constructorArgs: xdr.ScVal[] = [];
    constructorArgs.push(deployer.toScVal());
    constructorArgs.push(yld.toScVal());
    constructorArgs.push(usst.toScVal());
    const deployTx = new TransactionBuilder(account, {
        fee: BASE_FEE,
        networkPassphrase: Networks.TESTNET,
    })
        .addOperation(
            Operation.createCustomContract({
                address: deployer,
                wasmHash: wasmHashBuffer,
                constructorArgs,
                salt,
            })
        )
        .setTimeout(30)
        .build();
    const sim = await server.simulateTransaction(deployTx);
    if (rpc.Api.isSimulationError(sim)) {
        throw new Error("Simulation failed");
    }

    const prepared = rpc.assembleTransaction(deployTx, sim).build();
    prepared.sign(keypair);
    const sendResponse = await server.sendTransaction(prepared);

    console.log("TX Hash:", sendResponse.hash);

    if (sendResponse.status === "PENDING") {
        console.log("⏳ Waiting for contract creation...");
        let getResponse = await server.getTransaction(sendResponse.hash);

        while (getResponse.status === rpc.Api.GetTransactionStatus.NOT_FOUND) {
            await new Promise((resolve) => setTimeout(resolve, 1000));
            getResponse = await server.getTransaction(sendResponse.hash);
        }

        if (getResponse.status === rpc.Api.GetTransactionStatus.SUCCESS) {
            console.log(getResponse);
            const returnValue = getResponse.returnValue!;
            let contractIdBuffer1 = returnValue.address().contractId();
            let contractIdBuffer = Buffer.from(contractIdBuffer1 as any);
            const contractAddressStr = StrKey.encodeContract(contractIdBuffer);

            console.log(`✅ Contract created successfully!`);
            console.log(`📍 Contract Address: ${contractAddressStr}\n`, contractAddressStr);

            return contractAddressStr;
        } else {
            throw new Error(`Transaction failed: ${JSON.stringify(getResponse)}`);
        }
    } else {
        throw new Error(`Failed to send transaction: ${sendResponse.errorResult}`);
    }
}

main();
