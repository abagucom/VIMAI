import { homedir } from "node:os";
import { isAbsolute, normalize, resolve } from "node:path";

export type SessionScope = "current" | "all";

export function shortenPath(path: string): string {
	const home = homedir();
	if (path === home) return "~";
	if (path.startsWith(home + "/")) return "~" + path.slice(home.length);
	return path;
}

export function formatSessionDate(date: Date): string {
	const now = new Date();
	const isToday =
		date.getDate() === now.getDate() &&
		date.getMonth() === now.getMonth() &&
		date.getFullYear() === now.getFullYear();

	if (isToday) {
		return date.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });
	}
	return date.toLocaleDateString(undefined, {
		month: "short",
		day: "numeric",
		hour: "2-digit",
		minute: "2-digit",
	});
}

export function canonicalizePath(path: string | undefined): string | undefined {
	if (!path) return undefined;
	const resolved = isAbsolute(path) ? resolve(path) : path;
	return normalize(resolved);
}
