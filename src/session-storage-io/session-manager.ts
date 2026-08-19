import { SessionManager as BaseSessionManager } from "../session-storage/session-manager-class.js";
import {
	continueRecentSessionManager,
	createSessionManager,
	forkSessionManager,
	inMemorySessionManager,
	listAllSessions,
	listSessions,
	openSessionManager,
} from "../session-storage/session-manager-factory.js";
import type { SessionInfo, SessionListProgress } from "./session-manager-types.js";

export * from "./session-manager-types.js";
export * from "./session-manager-migration.js";
export * from "./session-manager-io.js";
export * from "../session-storage/session-manager-append.js";
export * from "../session-storage/session-manager-class.js";
export * from "../session-storage/session-manager-factory.js";

export class SessionManager extends BaseSessionManager {
	static create(cwd: string, sessionDir?: string): SessionManager {
		return createSessionManager(cwd, sessionDir) as SessionManager;
	}

	static open(path: string, sessionDir?: string, cwdOverride?: string): SessionManager {
		return openSessionManager(path, sessionDir, cwdOverride) as SessionManager;
	}

	static continueRecent(cwd: string, sessionDir?: string): SessionManager {
		return continueRecentSessionManager(cwd, sessionDir) as SessionManager;
	}

	static inMemory(cwd: string = process.cwd()): SessionManager {
		return inMemorySessionManager(cwd) as SessionManager;
	}

	static forkFrom(sourcePath: string, targetCwd: string, sessionDir?: string): SessionManager {
		return forkSessionManager(sourcePath, targetCwd, sessionDir) as SessionManager;
	}

	static async list(cwd: string, sessionDir?: string, onProgress?: SessionListProgress): Promise<SessionInfo[]> {
		return listSessions(cwd, sessionDir, onProgress);
	}

	static async listAll(onProgress?: SessionListProgress): Promise<SessionInfo[]> {
		return listAllSessions(onProgress);
	}
}
