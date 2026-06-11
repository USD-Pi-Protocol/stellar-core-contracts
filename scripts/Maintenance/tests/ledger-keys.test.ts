import assert from "assert";
import { Address, StrKey, xdr } from "@stellar/stellar-sdk";
import { instanceKey, keyXdr, parseKey, vecKey, wasmKey } from "../src/ledger-keys";
import { extendToFor, thresholdFor } from "../src/policy";
import { checkpointLedger, deriveKeys, isCursorError } from "../src/event-indexer";
import fs from "fs";
import path from "path";
import { collectFinalChanges, contractAddressesIn, ledgerKeyFromEntry, snapshotKey } from "../src/authoritative-indexer";
import { selectEventStream } from "../src/db";

const contract = StrKey.encodeContract(Buffer.alloc(32, 2));
const roundTrip = (key: xdr.LedgerKey) => assert.equal(parseKey(keyXdr(key)).toXDR("base64"), keyXdr(key));

roundTrip(instanceKey(contract));
roundTrip(wasmKey(Buffer.alloc(32, 1)));
roundTrip(vecKey(contract, "NftMetaData", [xdr.ScVal.scvU32(7)]));
assert.equal(thresholdFor("instance"), 100_000);
assert.equal(extendToFor("persistent"), 2_500_000);

const staking = deriveKeys(contract, "YieldDistributor", "StakingDisabledEvent", { id: 7, amount: 1 });
assert.equal(staking.length, 1);
assert.equal(staking[0].keyType, "StakingData");
assert.equal(staking[0].active, true);
assert.equal(checkpointLedger([{ ledger: 100 }, { ledger: 105 }], 999), 105);
assert.equal(checkpointLedger([], 999), 999);
assert.equal(isCursorError(new Error("cursor is expired")), true);
assert.equal(isCursorError(new Error("connection reset")), false);
assert.equal(selectEventStream(new Map(), new Set(), 25), 0);
assert.equal(selectEventStream(new Map([[0, 24]]), new Set(), 25), 0);
assert.equal(selectEventStream(new Map([[0, 25]]), new Set(), 25), 1);
assert.equal(selectEventStream(new Map([[0, 1]]), new Set([0]), 25), 1);

const registerAsset = deriveKeys(contract, "RegisterContract", "AddAssetEvent", { id: 3, asset: {} });
assert.deepEqual(registerAsset.map(key => key.keyType), ["Asset"]);
const registerDeposit = deriveKeys(contract, "RegisterContract", "AssetDepositIncrementEvent", { id: 3, amount: 1 });
assert.deepEqual(registerDeposit.map(key => key.keyType), ["AssetDeposits"]);
const unrelatedAsset = deriveKeys(contract, "Issuer", "DepositAssetEvent", { id: 3 });
assert.equal(unrelatedAsset.length, 0);

const persistentKey = vecKey(contract, "FutureUnknownKey", [xdr.ScVal.scvU32(9)]);
const persistentData = persistentKey.contractData();
const ledgerEntry = new xdr.LedgerEntry({
    lastModifiedLedgerSeq: 1,
    data: xdr.LedgerEntryData.contractData(new xdr.ContractDataEntry({
        ext: new xdr.ExtensionPoint(0),
        contract: persistentData.contract(),
        key: persistentData.key(),
        durability: persistentData.durability(),
        val: xdr.ScVal.scvU32(42),
    })),
    ext: new xdr.LedgerEntryExt(0),
});
assert.equal(keyXdr(ledgerKeyFromEntry(ledgerEntry)), keyXdr(persistentKey));

const created = xdr.LedgerEntryChange.ledgerEntryCreated(ledgerEntry);
const removed = xdr.LedgerEntryChange.ledgerEntryRemoved(persistentKey);
const fakeMeta: any = {
    nested: [created, removed],
    value: () => ({ evictedKeys: () => [persistentKey] }),
};
const finalChanges = collectFinalChanges(fakeMeta);
assert.equal(finalChanges.get(keyXdr(persistentKey))?.lifecycleStatus, "archived");

const accountEntry = new xdr.LedgerEntry({
    lastModifiedLedgerSeq: 1,
    data: xdr.LedgerEntryData.account(new xdr.AccountEntry({
        accountId: xdr.PublicKey.publicKeyTypeEd25519(Buffer.alloc(32, 3)),
        balance: xdr.Int64.fromString("10000000"),
        seqNum: xdr.Int64.fromString("1") as any,
        numSubEntries: 0,
        inflationDest: null,
        flags: 0,
        homeDomain: "",
        thresholds: Buffer.from([1, 0, 0, 0]),
        signers: [],
        ext: new xdr.AccountEntryExt(0),
    })),
    ext: new xdr.LedgerEntryExt(0),
});
const mixedChanges = collectFinalChanges({
    nested: [
        xdr.LedgerEntryChange.ledgerEntryUpdated(accountEntry),
        xdr.LedgerEntryChange.ledgerEntryState(accountEntry),
        created,
    ],
    value: () => ({ evictedKeys: () => [] }),
} as any);
assert.equal(mixedChanges.size, 1);
assert.equal(mixedChanges.get(keyXdr(persistentKey))?.lifecycleStatus, "live");

const snapshot = JSON.parse(fs.readFileSync(path.join(process.cwd(), "PROTOCOL_STATE_SNAPSHOT", "MASTER_STATE_REPORT.json"), "utf8"));
let snapshotKeys = 0;
for (const rawContract of Object.values(snapshot.contracts) as any[]) {
    for (const name of Object.keys(rawContract.persistentKeys || {})) {
        assert(snapshotKey(rawContract.address, name), `unsupported snapshot key: ${name}`);
        snapshotKeys++;
    }
}
assert.equal(snapshotKeys, 486);
assert.deepEqual(contractAddressesIn({ account: "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF", nested: [contract] }), [contract]);
console.log("ledger key tests passed");
