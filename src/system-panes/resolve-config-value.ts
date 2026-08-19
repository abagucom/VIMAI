export function resolveConfigValue<T>(value: T | undefined, defaultValue: T): T {
	return value !== undefined ? value : defaultValue;
}

export function resolveConfigValueOrThrow<T>(value: T | undefined, errorMessage: string): T {
	if (value === undefined) throw new Error(errorMessage);
	return value;
}

export function resolveConfigValueUncached<T>(value: T | undefined, defaultValue: T): T {
	return value !== undefined ? value : defaultValue;
}

export function resolveHeadersOrThrow(headers: Record<string, string> | undefined, errorMessage: string): Record<string, string> {
	if (!headers) throw new Error(errorMessage);
	return headers;
}
