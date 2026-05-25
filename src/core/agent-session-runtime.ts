import { existsSync, copyFileSync, mkdirSync } from "node:fs";
import { basename, join, resolve } from "node:path";
import { SessionManager } from "./session-manager.js";

export class SessionImportFileNotFoundError extends Error {
    readonly filePath: string;

    constructor(filePath: string) {
        super(`File not found: ${filePath}`);
        this.name = "SessionImportFileNotFoundError";
        this.filePath = filePath;
    }
}

export class AgentSessionRuntime {
    private _sessionManager: SessionManager;
    private _cwd: string;

    constructor(sessionManager: SessionManager) {
        this._sessionManager = sessionManager;
        this._cwd = sessionManager.getCwd();
    }

    get sessionManager(): SessionManager {
        return this._sessionManager;
    }

    get cwd(): string {
        return this._cwd;
    }

    async switchSession(sessionPath: string, options?: { cwdOverride?: string }): Promise<void> {
        const sessionManager = SessionManager.open(sessionPath, undefined, options?.cwdOverride);
        this._sessionManager = sessionManager;
        this._cwd = sessionManager.getCwd();
    }

    async newSession(options?: { parentSession?: string }): Promise<void> {
        const sessionDir = this._sessionManager.getSessionDir();
        const sessionManager = SessionManager.create(this._cwd, sessionDir);
        if (options?.parentSession) {
            sessionManager.newSession({ parentSession: options.parentSession });
        }
        this._sessionManager = sessionManager;
        this._cwd = sessionManager.getCwd();
    }

    async fork(entryId: string, position: "before" | "at" = "before"): Promise<string | undefined> {
        let targetLeafId: string | null = null;
        let selectedText: string | undefined;

        const selectedEntry = this._sessionManager.getEntry(entryId);
        if (!selectedEntry) {
            throw new Error("Invalid entry ID for forking");
        }

        if (position === "at") {
            targetLeafId = selectedEntry.id;
        } else {
            if (selectedEntry.type !== "message") {
                throw new Error("Invalid entry ID for forking");
            }
            targetLeafId = selectedEntry.parentId;
        }

        if (this._sessionManager.isPersisted()) {
            const currentSessionFile = this._sessionManager.getSessionFile();
            if (!currentSessionFile) {
                throw new Error("Persisted session is missing a session file");
            }
            const sessionDir = this._sessionManager.getSessionDir();
            if (!targetLeafId) {
                const sessionManager = SessionManager.create(this._cwd, sessionDir);
                sessionManager.newSession({ parentSession: currentSessionFile });
                this._sessionManager = sessionManager;
                this._cwd = sessionManager.getCwd();
                return selectedText;
            }

            const sessionManager = SessionManager.open(currentSessionFile, sessionDir);
            const forkedSessionPath = sessionManager.createBranchedSession(targetLeafId);
            if (!forkedSessionPath) {
                throw new Error("Failed to create forked session");
            }
            this._sessionManager = sessionManager;
            this._cwd = sessionManager.getCwd();
            return selectedText;
        }

        const sessionManager = this._sessionManager;
        if (!targetLeafId) {
            sessionManager.newSession({ parentSession: this._sessionManager.getSessionFile() });
        } else {
            sessionManager.createBranchedSession(targetLeafId);
        }
        this._sessionManager = sessionManager;
        this._cwd = sessionManager.getCwd();
        return selectedText;
    }

    async importFromJsonl(inputPath: string, cwdOverride?: string): Promise<void> {
        const resolvedPath = resolve(inputPath);
        if (!existsSync(resolvedPath)) {
            throw new SessionImportFileNotFoundError(resolvedPath);
        }

        const sessionDir = this._sessionManager.getSessionDir();
        if (!existsSync(sessionDir)) {
            mkdirSync(sessionDir, { recursive: true });
        }

        const destinationPath = join(sessionDir, basename(resolvedPath));
        if (resolve(destinationPath) !== resolvedPath) {
            copyFileSync(resolvedPath, destinationPath);
        }

        const sessionManager = SessionManager.open(destinationPath, sessionDir, cwdOverride);
        this._sessionManager = sessionManager;
        this._cwd = sessionManager.getCwd();
    }

    static create(cwd: string): AgentSessionRuntime {
        const sessionManager = SessionManager.continueRecent(cwd);
        return new AgentSessionRuntime(sessionManager);
    }
}
