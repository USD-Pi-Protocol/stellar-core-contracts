import { Address, xdr } from "@stellar/stellar-sdk";
import { StorageKind } from "./types";

export function contractDataKey(
	contractId: string,
	key: xdr.ScVal,
): xdr.LedgerKey {
	return xdr.LedgerKey.contractData(
		new xdr.LedgerKeyContractData({
			contract: new Address(contractId).toScAddress(),
			key,
			durability: xdr.ContractDataDurability.persistent(),
		}),
	);
}

export function instanceKey(contractId: string): xdr.LedgerKey {
	return contractDataKey(
		contractId,
		xdr.ScVal.scvLedgerKeyContractInstance(),
	);
}

export function wasmKey(hash: Buffer): xdr.LedgerKey {
	return xdr.LedgerKey.contractCode(new xdr.LedgerKeyContractCode({ hash }));
}

export function vecKey(
	contractId: string,
	symbol: string,
	values: xdr.ScVal[],
): xdr.LedgerKey {
	return contractDataKey(
		contractId,
		xdr.ScVal.scvVec([xdr.ScVal.scvSymbol(symbol), ...values]),
	);
}

export function keyXdr(key: xdr.LedgerKey): string {
	return key.toXDR("base64");
}
export function parseKey(xdrValue: string): xdr.LedgerKey {
	return xdr.LedgerKey.fromXDR(xdrValue, "base64");
}

export function storageKind(key: xdr.LedgerKey): StorageKind {
	return key.switch() === xdr.LedgerEntryType.contractCode()
		? "wasm"
		: "persistent";
}
