import * as fs from "node:fs";

export function watchWithErrorHandler(
	path: string,
	listener: (eventType: string, filename: string | null) => void,
	onError?: (error: Error) => void,
): fs.FSWatcher | null {
	try {
		const watcher = fs.watch(path, { recursive: false }, (eventType, filename) => {
			listener(eventType, filename ? filename.toString() : null);
		});
		if (onError) {
			watcher.on("error", onError);
		}
		return watcher;
	} catch (err) {
		if (onError && err instanceof Error) onError(err);
		return null;
	}
}

export function closeWatcher(watcher?: fs.FSWatcher): void {
	if (!watcher) return;
	try {
		watcher.close();
	} catch {
		// Ignore close errors
	}
}
