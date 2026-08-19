export const HTTP_IDLE_TIMEOUT_CHOICES: number[] = [10000, 30000, 60000, 120000, 300000];

export function formatHttpIdleTimeoutMs(ms: number): string {
	const seconds = Math.round(ms / 1000);
	if (seconds < 60) return `${seconds}s`;
	const minutes = Math.round(seconds / 60);
	return `${minutes}m`;
}
