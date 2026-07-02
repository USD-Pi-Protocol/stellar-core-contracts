export function log(event: string, fields: Record<string, unknown> = {}): void {
	console.log(
		JSON.stringify(
			{ timestamp: new Date().toISOString(), event, ...fields },
			bigintReplacer,
		),
	);
}

export function logError(event: string, error: unknown): void {
	const value =
		error instanceof Error
			? { message: errorMessage(error.message), stack: error.stack }
			: { message: errorMessage(error) };
	console.error(
		JSON.stringify({
			timestamp: new Date().toISOString(),
			event,
			error: value,
		}),
	);
}

export function errorMessage(error: unknown): string {
	if (typeof error === "string") return error;
	if (error instanceof AggregateError) {
		const inner = error.errors
			?.map((e: unknown) => errorMessage(e))
			.filter(Boolean)
			.join("; ");
		return inner || error.message || "AggregateError";
	}
	if (error instanceof Error) return error.message || error.constructor.name;
	try {
		return JSON.stringify(error, bigintReplacer);
	} catch (_) {
		return String(error);
	}
}

function bigintReplacer(_key: string, value: unknown) {
	return typeof value === "bigint" ? value.toString() : value;
}
