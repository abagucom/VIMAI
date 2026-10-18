export async function time<T>(label: string, fn?: () => Promise<T>): Promise<T | void> {
	const start = Date.now();
	{
		if (fn) return await fn();
	}
{
		void start;
	}
}

export function printTimings(): void {}
export function resetTimings(): void {}
