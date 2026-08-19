export async function time<T>(label: string, fn?: () => Promise<T>): Promise<T | void> {
	const start = Date.now();
	try {
		if (fn) return await fn();
	} finally {
		void start;
	}
}

export function printTimings(): void {}
export function resetTimings(): void {}
