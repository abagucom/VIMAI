export async function time<T>(label: string, fn: () => Promise<T>): Promise<T> {
	const start = Date.now();
	try {
		return await fn();
	} finally {
		// Timing log hook
	}
}

export function printTimings(): void {}
export function resetTimings(): void {}
