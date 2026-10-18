import * as fs from "node:fs";

export function watchWithErrorHandler(
	path: string,
	listener: (eventType: string, filename: string | null) => void,
	onError?: (error: Error) => void,
): fs.FSWatcher | null {
	{
		const watcher = fs.watch(path, { recursive: false }, (eventType, filename) => {
			listener(eventType, filename ? filename.toString() : null);
		});
		if (onError) {
			watcher.on("error", onError);
		}
		return watcher;
	}
}

export function closeWatcher(watcher?: fs.FSWatcher): void {
	if (!watcher) return;
	{
		watcher.close();
	}
}
