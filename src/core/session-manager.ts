import { randomUUID } from "node:crypto";
import {
    appendFileSync,
    closeSync,
    existsSync,
    mkdirSync,
    openSync,
    readdirSync,
    readFileSync,
    readSync,
    statSync,
    writeFileSync,
} from "node:fs";
import { readdir, readFile, stat } from "node:fs/promises";
import { join, resolve } from "node:path";
import * as os from "node:os";

export const CURRENT_SESSION_VERSION = 3;

export interface SessionHeader {
    type: "session";
    version?: number;
    id: string;
    timestamp: string;
    cwd: string;
    parentSession?: string;
}

export interface NewSessionOptions {
    id?: string;
    parentSession?: string;
}

export interface SessionEntryBase {
    type: string;
    id: string;
    parentId: string | null;
    timestamp: string;
}

export interface SessionMessageEntry extends SessionEntryBase {
    type: "message";
    message: any; // Using any for VIMAI's AgentMessage format abstraction
}

export interface ThinkingLevelChangeEntry extends SessionEntryBase {
    type: "thinking_level_change";
    thinkingLevel: string;
}

export interface ModelChangeEntry extends SessionEntryBase {
    type: "model_change";
    provider: string;
    modelId: string;
}

export interface CompactionEntry<T = unknown> extends SessionEntryBase {
    type: "compaction";
    summary: string;
    firstKeptEntryId: string;
    tokensBefore: number;
    details?: T;
    fromHook?: boolean;
}

export interface BranchSummaryEntry<T = unknown> extends SessionEntryBase {
    type: "branch_summary";
    fromId: string;
    summary: string;
    details?: T;
    fromHook?: boolean;
}

export interface SessionInfoEntry extends SessionEntryBase {
    type: "session_info";
    name?: string;
}

export interface CustomEntry<T = unknown> extends SessionEntryBase {
    type: "custom";
    customType: string;
    data?: T;
}

export interface CustomMessageEntry<T = unknown> extends SessionEntryBase {
    type: "custom_message";
    customType: string;
    content: string | unknown[];
    details?: T;
    display: boolean;
}

export interface LabelEntry extends SessionEntryBase {
    type: "label";
    targetId: string;
    label: string | undefined;
}

export type SessionEntry =
    | SessionMessageEntry
    | ThinkingLevelChangeEntry
    | ModelChangeEntry
    | CompactionEntry
    | BranchSummaryEntry
    | SessionInfoEntry
    | CustomEntry
    | CustomMessageEntry
    | LabelEntry;

export type FileEntry = SessionHeader | SessionEntry;

export interface SessionTreeNode {
    entry: SessionEntry;
    children: SessionTreeNode[];
}

export interface SessionInfo {
    path: string;
    id: string;
    cwd: string;
    name?: string;
    parentSessionPath?: string;
    created: Date;
    modified: Date;
    messageCount: number;
    firstMessage: string;
    allMessagesText: string;
}

function createSessionId(): string {
    return randomUUID();
}

function generateId(byId: { has(id: string): boolean }): string {
    for (let i = 0; i < 100; i++) {
        const id = randomUUID().slice(0, 8);
        if (!byId.has(id)) return id;
    }
    return randomUUID();
}

export function getDefaultAgentDir(): string {
    return join(os.homedir(), '.vimai');
}

export function getDefaultSessionDir(cwd: string, agentDir: string = getDefaultAgentDir()): string {
    const safePath = `--${cwd.replace(/^[/\\]/, "").replace(/[/\\:]/g, "-")}--`;
    const sessionDir = join(agentDir, "sessions", safePath);
    if (!existsSync(sessionDir)) {
        mkdirSync(sessionDir, { recursive: true });
    }
    return sessionDir;
}

export function loadEntriesFromFile(filePath: string): FileEntry[] {
    if (!existsSync(filePath)) return [];

    const content = readFileSync(filePath, "utf8");
    const entries: FileEntry[] = [];
    const lines = content.trim().split("\n");

    for (const line of lines) {
        if (!line.trim()) continue;
        try {
            const entry = JSON.parse(line) as FileEntry;
            entries.push(entry);
        } catch {
            // Skip malformed lines
        }
    }

    if (entries.length === 0) return entries;
    const header = entries[0];
    if (header.type !== "session" || typeof (header as any).id !== "string") {
        return [];
    }

    return entries;
}

function isValidSessionFile(filePath: string): boolean {
    try {
        const fd = openSync(filePath, "r");
        const buffer = Buffer.alloc(512);
        const bytesRead = readSync(fd, buffer, 0, 512, 0);
        closeSync(fd);
        const firstLine = buffer.toString("utf8", 0, bytesRead).split("\n")[0];
        if (!firstLine) return false;
        const header = JSON.parse(firstLine);
        return header.type === "session" && typeof header.id === "string";
    } catch {
        return false;
    }
}

export function findMostRecentSession(sessionDir: string): string | null {
    try {
        const files = readdirSync(sessionDir)
            .filter((f) => f.endsWith(".jsonl"))
            .map((f) => join(sessionDir, f))
            .filter(isValidSessionFile)
            .map((path) => ({ path, mtime: statSync(path).mtime }))
            .sort((a, b) => b.mtime.getTime() - a.mtime.getTime());

        return files[0]?.path || null;
    } catch {
        return null;
    }
}

export class SessionManager {
    private sessionId: string = "";
    private sessionFile: string | undefined;
    private sessionDir: string;
    private cwd: string;
    private persist: boolean;
    private flushed: boolean = false;
    private fileEntries: FileEntry[] = [];
    private byId: Map<string, SessionEntry> = new Map();
    private leafId: string | null = null;

    private constructor(cwd: string, sessionDir: string, sessionFile: string | undefined, persist: boolean) {
        this.cwd = cwd;
        this.sessionDir = sessionDir;
        this.persist = persist;
        if (persist && this.sessionDir && !existsSync(this.sessionDir)) {
            mkdirSync(this.sessionDir, { recursive: true });
        }

        if (sessionFile) {
            this.setSessionFile(sessionFile);
        } else {
            this.newSession();
        }
    }

    setSessionFile(sessionFile: string): void {
        this.sessionFile = sessionFile;
        if (existsSync(this.sessionFile)) {
            this.fileEntries = loadEntriesFromFile(this.sessionFile);
            if (this.fileEntries.length === 0) {
                const explicitPath = this.sessionFile;
                this.newSession();
                this.sessionFile = explicitPath;
                this._rewriteFile();
                this.flushed = true;
                return;
            }

            const header = this.fileEntries.find((e) => e.type === "session") as SessionHeader | undefined;
            this.sessionId = header?.id ?? createSessionId();
            this._buildIndex();
            this.flushed = true;
        } else {
            const explicitPath = this.sessionFile;
            this.newSession();
            this.sessionFile = explicitPath;
        }
    }

    newSession(options?: NewSessionOptions): string | undefined {
        this.sessionId = options?.id ?? createSessionId();
        const timestamp = new Date().toISOString();
        const header: SessionHeader = {
            type: "session",
            version: CURRENT_SESSION_VERSION,
            id: this.sessionId,
            timestamp,
            cwd: this.cwd,
            parentSession: options?.parentSession,
        };
        this.fileEntries = [header];
        this.byId.clear();
        this.leafId = null;
        this.flushed = false;

        if (this.persist) {
            const fileTimestamp = timestamp.replace(/[:.]/g, "-");
            this.sessionFile = join(this.getSessionDir(), `${fileTimestamp}_${this.sessionId}.jsonl`);
        }
        return this.sessionFile;
    }

    private _buildIndex(): void {
        this.byId.clear();
        this.leafId = null;
        for (const entry of this.fileEntries) {
            if (entry.type === "session") continue;
            this.byId.set(entry.id, entry as SessionEntry);
            this.leafId = entry.id;
        }
    }

    private _rewriteFile(): void {
        if (!this.persist || !this.sessionFile) return;
        const content = `${this.fileEntries.map((e) => JSON.stringify(e)).join("\n")}\n`;
        writeFileSync(this.sessionFile, content);
    }

    isPersisted(): boolean {
        return this.persist;
    }

    getCwd(): string {
        return this.cwd;
    }

    getSessionDir(): string {
        return this.sessionDir;
    }

    getSessionId(): string {
        return this.sessionId;
    }

    getSessionFile(): string | undefined {
        return this.sessionFile;
    }

    _persist(entry: SessionEntry): void {
        if (!this.persist || !this.sessionFile) return;

        // In VIMAI we can always flush
        if (!this.flushed) {
            for (const e of this.fileEntries) {
                appendFileSync(this.sessionFile, `${JSON.stringify(e)}\n`);
            }
            this.flushed = true;
        } else {
            appendFileSync(this.sessionFile, `${JSON.stringify(entry)}\n`);
        }
    }

    private _appendEntry(entry: SessionEntry): void {
        this.fileEntries.push(entry);
        this.byId.set(entry.id, entry);
        this.leafId = entry.id;
        this._persist(entry);
    }

    appendMessage(message: any): string {
        const entry: SessionMessageEntry = {
            type: "message",
            id: generateId(this.byId),
            parentId: this.leafId,
            timestamp: new Date().toISOString(),
            message,
        };
        this._appendEntry(entry);
        return entry.id;
    }

    appendThinkingLevelChange(thinkingLevel: string, _source?: string): string {
        const entry: ThinkingLevelChangeEntry = {
            type: "thinking_level_change",
            id: generateId(this.byId),
            parentId: this.leafId,
            timestamp: new Date().toISOString(),
            thinkingLevel,
        };
        this._appendEntry(entry);
        return entry.id;
    }

    appendModelChange(provider: string, modelId: string): string {
        const entry: ModelChangeEntry = {
            type: "model_change",
            id: generateId(this.byId),
            parentId: this.leafId,
            timestamp: new Date().toISOString(),
            provider,
            modelId,
        };
        this._appendEntry(entry);
        return entry.id;
    }

    appendCompaction<T = unknown>(
        summary: string,
        firstKeptEntryId: string,
        tokensBefore: number,
        details?: T,
        fromHook?: boolean,
    ): string {
        const entry: CompactionEntry<T> = {
            type: "compaction",
            id: generateId(this.byId),
            parentId: this.leafId,
            timestamp: new Date().toISOString(),
            summary,
            firstKeptEntryId,
            tokensBefore,
            details,
            fromHook,
        };
        this._appendEntry(entry);
        return entry.id;
    }

    appendCustomEntry(customType: string, data?: unknown): string {
        const entry: CustomEntry = {
            type: "custom",
            customType,
            data,
            id: generateId(this.byId),
            parentId: this.leafId,
            timestamp: new Date().toISOString(),
        };
        this._appendEntry(entry);
        return entry.id;
    }

    appendCustomMessageEntry<T = unknown>(
        customType: string,
        content: string | unknown[],
        display: boolean = true,
        details?: T,
    ): string {
        const entry: CustomMessageEntry<T> = {
            type: "custom_message",
            customType,
            content,
            display,
            details,
            id: generateId(this.byId),
            parentId: this.leafId,
            timestamp: new Date().toISOString(),
        };
        this._appendEntry(entry);
        return entry.id;
    }

    appendLabelChange(targetId: string, label: string | undefined): string {
        if (!this.byId.has(targetId)) {
            throw new Error(`Entry ${targetId} not found`);
        }

        const entry: LabelEntry = {
            type: "label",
            id: generateId(this.byId),
            parentId: this.leafId,
            timestamp: new Date().toISOString(),
            targetId,
            label,
        };
        this._appendEntry(entry);
        return entry.id;
    }

    getLeafId(): string | null {
        return this.leafId;
    }

    getLeafEntry(): SessionEntry | undefined {
        return this.leafId ? this.byId.get(this.leafId) : undefined;
    }

    getEntry(id: string): SessionEntry | undefined {
        return this.byId.get(id);
    }

    getChildren(parentId: string): SessionEntry[] {
        const children: SessionEntry[] = [];
        for (const entry of this.byId.values()) {
            if (entry.parentId === parentId) {
                children.push(entry);
            }
        }
        return children;
    }

    getBranch(fromId?: string): SessionEntry[] {
        const path: SessionEntry[] = [];
        const startId = fromId ?? this.leafId;
        let current = startId ? this.byId.get(startId) : undefined;
        while (current) {
            path.unshift(current);
            current = current.parentId ? this.byId.get(current.parentId) : undefined;
        }
        return path;
    }

    getHeader(): SessionHeader | null {
        const h = this.fileEntries.find((e) => e.type === "session");
        return h ? (h as SessionHeader) : null;
    }

    getEntries(): SessionEntry[] {
        return this.fileEntries.filter((e): e is SessionEntry => e.type !== "session");
    }

    getTree(): SessionTreeNode[] {
        const entries = this.getEntries();
        const nodeMap = new Map<string, SessionTreeNode>();
        const roots: SessionTreeNode[] = [];

        for (const entry of entries) {
            nodeMap.set(entry.id, { entry, children: [] });
        }

        for (const entry of entries) {
            const node = nodeMap.get(entry.id)!;
            if (entry.parentId === null || entry.parentId === entry.id) {
                roots.push(node);
            } else {
                const parent = nodeMap.get(entry.parentId);
                if (parent) {
                    parent.children.push(node);
                } else {
                    roots.push(node);
                }
            }
        }

        const stack: SessionTreeNode[] = [...roots];
        while (stack.length > 0) {
            const node = stack.pop()!;
            node.children.sort((a, b) => new Date(a.entry.timestamp).getTime() - new Date(b.entry.timestamp).getTime());
            stack.push(...node.children);
        }

        return roots;
    }

    branch(branchFromId: string): void {
        if (!this.byId.has(branchFromId)) {
            throw new Error(`Entry ${branchFromId} not found`);
        }
        this.leafId = branchFromId;
    }

    resetLeaf(): void {
        this.leafId = null;
    }

    branchWithSummary(branchFromId: string | null, summary: string, details?: unknown, fromHook?: boolean): string {
        if (branchFromId !== null && !this.byId.has(branchFromId)) {
            throw new Error(`Entry ${branchFromId} not found`);
        }
        this.leafId = branchFromId;
        const entry: BranchSummaryEntry = {
            type: "branch_summary",
            id: generateId(this.byId),
            parentId: branchFromId,
            timestamp: new Date().toISOString(),
            fromId: branchFromId ?? "root",
            summary,
            details,
            fromHook,
        };
        this._appendEntry(entry);
        return entry.id;
    }

    createBranchedSession(leafId: string): string | undefined {
        const previousSessionFile = this.sessionFile;
        const path = this.getBranch(leafId);
        if (path.length === 0) {
            throw new Error(`Entry ${leafId} not found`);
        }

        const newSessionId = createSessionId();
        const timestamp = new Date().toISOString();
        const fileTimestamp = timestamp.replace(/[:.]/g, "-");
        const newSessionFile = join(this.getSessionDir(), `${fileTimestamp}_${newSessionId}.jsonl`);

        const header: SessionHeader = {
            type: "session",
            version: CURRENT_SESSION_VERSION,
            id: newSessionId,
            timestamp,
            cwd: this.cwd,
            parentSession: this.persist ? previousSessionFile : undefined,
        };

        if (this.persist) {
            this.fileEntries = [header, ...path];
            this.sessionId = newSessionId;
            this.sessionFile = newSessionFile;
            this._buildIndex();
            this._rewriteFile();
            this.flushed = true;
            return newSessionFile;
        }

        this.fileEntries = [header, ...path];
        this.sessionId = newSessionId;
        this._buildIndex();
        return undefined;
    }

    static create(cwd: string, sessionDir?: string): SessionManager {
        const dir = sessionDir ? sessionDir : getDefaultSessionDir(cwd);
        return new SessionManager(cwd, dir, undefined, true);
    }

    static open(path: string, sessionDir?: string, cwdOverride?: string): SessionManager {
        const resolvedPath = resolve(path);
        const entries = loadEntriesFromFile(resolvedPath);
        const header = entries.find((e) => e.type === "session") as SessionHeader | undefined;
        const cwd = cwdOverride ?? header?.cwd ?? process.cwd();
        const dir = sessionDir ? sessionDir : resolve(resolvedPath, "..");
        return new SessionManager(cwd, dir, resolvedPath, true);
    }

    static continueRecent(cwd: string, sessionDir?: string): SessionManager {
        const dir = sessionDir ? sessionDir : getDefaultSessionDir(cwd);
        const mostRecent = findMostRecentSession(dir);
        if (mostRecent) {
            return SessionManager.open(mostRecent, dir);
        }
        return new SessionManager(cwd, dir, undefined, true);
    }

    static inMemory(cwd: string = process.cwd()): SessionManager {
        return new SessionManager(cwd, "", undefined, false);
    }

    static forkFrom(sourcePath: string, targetCwd: string, sessionDir?: string): SessionManager {
        const resolvedSourcePath = resolve(sourcePath);
        const resolvedTargetCwd = resolve(targetCwd);
        const sourceEntries = loadEntriesFromFile(resolvedSourcePath);
        if (sourceEntries.length === 0) {
            throw new Error(`Cannot fork: source session file is empty or invalid: ${resolvedSourcePath}`);
        }

        const dir = sessionDir ? sessionDir : getDefaultSessionDir(resolvedTargetCwd);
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
    buildSessionContext(): { messages: import("@earendil-works/vimai-agent-core").AgentMessage[] } {
        return buildSessionContext(this.getEntries());
    }

    appendSessionInfo(name: string): string {
        const entry: SessionInfoEntry = {
            type: "session_info",
            id: generateId(this.byId),
            parentId: this.leafId,
            timestamp: new Date().toISOString(),
            name: name.trim(),
        };
        this._appendEntry(entry);
        return entry.id;
    }

    getSessionName(): string | undefined {
        const entries = this.getEntries();
        for (let index = entries.length - 1; index >= 0; index -= 1) {
            const entry = entries[index];
            if (entry.type === "session_info") {
                return entry.name?.trim() || undefined;
            }
        }
        return undefined;
    }

}

export type ReadonlySessionManager = Pick<SessionManager, 'getBranch' | 'getEntry' | 'getLeafId' | 'getEntries' | 'getChildren' | 'getHeader'>;

export function buildSessionContext(entries: SessionEntry[]): { messages: import("@earendil-works/vimai-agent-core").AgentMessage[] } {
    const messages: import("@earendil-works/vimai-agent-core").AgentMessage[] = [];
    for (const e of entries) {
        if (e.type === "message") {
            messages.push(e.message as import("@earendil-works/vimai-agent-core").AgentMessage);
            continue;
        }

        if (e.type === "custom_message") {
            messages.push({
                role: 'user',
                content: e.content,
            } as import("@earendil-works/vimai-agent-core").AgentMessage);
        }
    }
    return { messages };
}

export function getLatestCompactionEntry(entries: SessionEntry[]): CompactionEntry | null {
    for (let index = entries.length - 1; index >= 0; index -= 1) {
        const entry = entries[index];
        if (entry.type === 'compaction') {
            return entry;
        }
    }

    return null;
}
