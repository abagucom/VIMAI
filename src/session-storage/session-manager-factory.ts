import { appendFileSync, existsSync, mkdirSync, readdirSync } from "node:fs";
import { join, resolve } from "node:path";
import { getSessionsDir } from "../app/app-entry/config.js";
import { normalizePath, resolvePath } from "../utils/fs/paths.ts";
import { SessionManager } from "./session-manager-class.js";
import {
	buildSessionInfo,
	findMostRecentSession,
	getDefaultSessionDir,
	listSessionsFromDir,
	loadEntriesFromFile,
} from "../session-storage-io/session-manager-io.js";
import { createSessionId } from "../session-storage-io/session-manager-migration.js";
import { CURRENT_SESSION_VERSION, type SessionHeader, type SessionInfo, type SessionListProgress } from "../session-storage-io/session-manager-types.js";

export function createSessionManager(cwd: string, sessionDir?: string): SessionManager {
	const dir = sessionDir ? normalizePath(sessionDir) : getDefaultSessionDir(cwd);
	return new SessionManager(cwd, dir, undefined, true);
}

export function openSessionManager(path: string, sessionDir?: string, cwdOverride?: string): SessionManager {
	const resolvedPath = resolvePath(path);
	const entries = loadEntriesFromFile(resolvedPath);
	const header = entries.find((e) => e.type === "session") as SessionHeader | undefined;
	const cwd = cwdOverride ?? header?.cwd ?? process.cwd();
	const dir = sessionDir ? normalizePath(sessionDir) : resolve(resolvedPath, "..");
	return new SessionManager(cwd, dir, resolvedPath, true);
}

export function continueRecentSessionManager(cwd: string, sessionDir?: string): SessionManager {
	const dir = sessionDir ? normalizePath(sessionDir) : getDefaultSessionDir(cwd);
	const mostRecent = findMostRecentSession(dir);
	if (mostRecent) {
		return new SessionManager(cwd, dir, mostRecent, true);
	}
	return new SessionManager(cwd, dir, undefined, true);
}

export function inMemorySessionManager(cwd: string = process.cwd()): SessionManager {
	return new SessionManager(cwd, "", undefined, false);
}

export function forkSessionManager(sourcePath: string, targetCwd: string, sessionDir?: string): SessionManager {
	const resolvedSourcePath = resolvePath(sourcePath);
	const resolvedTargetCwd = resolvePath(targetCwd);
	const sourceEntries = loadEntriesFromFile(resolvedSourcePath);
	if (sourceEntries.length === 0) {
		throw new Error(`Cannot fork: source session file is empty or invalid: ${resolvedSourcePath}`);
	}

	const dir = sessionDir ? normalizePath(sessionDir) : getDefaultSessionDir(resolvedTargetCwd);
	if (!existsSync(dir)) {
		mkdirSync(dir, { recursive: true });
	}

	const newSessionId = createSessionId();
	const timestamp = new Date().toISOString();
	const fileTimestamp = timestamp.replace(/[:.]/g, "-");
	const newSessionFile = join(dir, `${fileTimestamp}_${newSessionId}.jsonl`);

	const newHeader: SessionHeader = {
		type: "session",
		version: CURRENT_SESSION_VERSION,
		id: newSessionId,
		timestamp,
		cwd: resolvedTargetCwd,
		parentSession: resolvedSourcePath,
	};
	appendFileSync(newSessionFile, `${JSON.stringify(newHeader)}\n`);

	for (const entry of sourceEntries) {
		if (entry.type !== "session") {
			appendFileSync(newSessionFile, `${JSON.stringify(entry)}\n`);
		}
	}

	return new SessionManager(resolvedTargetCwd, dir, newSessionFile, true);
}

export async function listSessions(cwd: string, sessionDir?: string, onProgress?: SessionListProgress): Promise<SessionInfo[]> {
	const dir = sessionDir ? normalizePath(sessionDir) : getDefaultSessionDir(cwd);
	const sessions = await listSessionsFromDir(dir, onProgress);
	sessions.sort((a, b) => b.modified.getTime() - a.modified.getTime());
	return sessions;
}

export async function listAllSessions(onProgress?: SessionListProgress): Promise<SessionInfo[]> {
	const sessionsDir = getSessionsDir();
	try {
		if (!existsSync(sessionsDir)) return [];
		const entries = readdirSync(sessionsDir, { withFileTypes: true });
		const dirs = entries.filter((e) => e.isDirectory()).map((e) => join(sessionsDir, e.name));

		const allFiles: string[] = [];
		for (const dir of dirs) {
			try {
				const files = readdirSync(dir).filter((f) => f.endsWith(".jsonl"));
				allFiles.push(...files.map((f) => join(dir, f)));
			} catch {}
		}

		let loaded = 0;
		const sessions: SessionInfo[] = [];
		for (const file of allFiles) {
			const info = await buildSessionInfo(file);
			if (info) sessions.push(info);
			loaded++;
			onProgress?.(loaded, allFiles.length);
		}

		sessions.sort((a, b) => b.modified.getTime() - a.modified.getTime());
		return sessions;
	} catch {
		return [];
	}
}
