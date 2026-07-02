export const INSTANCE_THRESHOLD = 100_000;
export const INSTANCE_EXTEND_TO = 500_000;
export const PERSISTENT_THRESHOLD = 500_000;
export const PERSISTENT_EXTEND_TO = 2_500_000;

export function thresholdFor(kind: string): number {
	return kind === "instance" || kind === "wasm"
		? INSTANCE_THRESHOLD
		: PERSISTENT_THRESHOLD;
}

export function extendToFor(kind: string): number {
	return kind === "instance" || kind === "wasm"
		? INSTANCE_EXTEND_TO
		: PERSISTENT_EXTEND_TO;
}
