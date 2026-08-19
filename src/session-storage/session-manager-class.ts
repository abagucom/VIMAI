import { appendFileSync, existsSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import type { AssistantMessage, Message, TextContent } from "@earendil-works/vimai-ai";
import { normalizePath, resolvePath } from "../utils/fs/paths.ts";

import { type BashExecutionMessage, type CustomMessage } from "../../packages/agent/src/harness-output-text/messages.js";
import {
	appendBranchWithSummaryEntry,
	appendCompactionEntry,
	appendCustomEntryData,
	appendCustomMessageEntryData,
	appendLabelChangeEntry,
	appendMessageEntry,
	appendModelChangeEntry,
	appendSessionInfoEntry,
	appendThinkingLevelChangeEntry,
} from "./session-manager-append.js";
import { createBranchedSessionImpl } from "./session-manager-branch.js";
import { loadEntriesFromFile } from "../session-storage-io/session-manager-io.js";
import { buildSessionContext, createSessionId, migrateToCurrentVersion } from "../session-storage-io/session-manager-migration.js";
import {
	CURRENT_SESSION_VERSION,
	type FileEntry,
	type NewSessionOptions,
	type SessionContext,
	type SessionEntry,
	type SessionHeader,
	type SessionTreeNode,
} from "../session-storage-io/session-manager-types.js";

export class SessionManager {
	sessionId: string = "";
	sessionFile: string | undefined;
	sessionDir: string;
	cwd: string;
	persist: boolean;
	flushed: boolean = false;
	fileEntries: FileEntry[] = [];
	byId: Map<string, SessionEntry> = new Map();
	labelsById: Map<string, string> = new Map();
	labelTimestampsById: Map<string, string> = new Map();
	leafId: string | null = null;

	constructor(cwd: string, sessionDir: string, sessionFile: string | undefined, persist: boolean) {
		this.cwd = resolvePath(cwd);
		this.sessionDir = normalizePath(sessionDir);
		this.persist = persist;
		if (persist && this.sessionDir && !existsSync(this.sessionDir)) {
			mkdirSync(this.sessionDir, { recursive: true });
		}
		if (sessionFile) this.setSessionFile(sessionFile);
		else this.newSession();
	}

	setSessionFile(sessionFile: string): void {
		this.sessionFile = resolvePath(sessionFile);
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
			if (migrateToCurrentVersion(this.fileEntries)) this._rewriteFile();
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
		this.labelsById.clear();
		this.leafId = null;
		this.flushed = false;

		if (this.persist) {
			const fileTimestamp = timestamp.replace(/[:.]/g, "-");
			this.sessionFile = join(this.getSessionDir(), `${fileTimestamp}_${this.sessionId}.jsonl`);
		}
		return this.sessionFile;
	}

	_buildIndex(): void {
		this.byId.clear();
		this.labelsById.clear();
		this.labelTimestampsById.clear();
		this.leafId = null;
		for (const entry of this.fileEntries) {
			if (entry.type === "session") continue;
			this.byId.set(entry.id, entry);
			this.leafId = entry.id;
			if (entry.type === "label") {
				if (entry.label) {
					this.labelsById.set(entry.targetId, entry.label);
					this.labelTimestampsById.set(entry.targetId, entry.timestamp);
				} else {
					this.labelsById.delete(entry.targetId);
					this.labelTimestampsById.delete(entry.targetId);
				}
			}
		}
	}

	_rewriteFile(): void {
		if (!this.persist || !this.sessionFile) return;
		const content = `${this.fileEntries.map((e) => JSON.stringify(e)).join("\n")}\n`;
		writeFileSync(this.sessionFile, content);
	}

	isPersisted(): boolean { return this.persist; }
	getCwd(): string { return this.cwd; }
	getSessionDir(): string { return this.sessionDir; }
	getSessionId(): string { return this.sessionId; }
	getSessionFile(): string | undefined { return this.sessionFile; }

	_persist(entry: SessionEntry): void {
		if (!this.persist || !this.sessionFile) return;
		const hasAssistant = this.fileEntries.some((e) => e.type === "message" && (e.message as AssistantMessage).role === "assistant");
		if (!hasAssistant) {
			this.flushed = false;
			return;
		}
		if (!this.flushed) {
			for (const e of this.fileEntries) appendFileSync(this.sessionFile, `${JSON.stringify(e)}\n`);
			this.flushed = true;
		} else {
			appendFileSync(this.sessionFile, `${JSON.stringify(entry)}\n`);
		}
	}

	_appendEntry(entry: SessionEntry): void {
		this.fileEntries.push(entry);
		this.byId.set(entry.id, entry);
		this.leafId = entry.id;
		this._persist(entry);
	}

	appendMessage(message: Message | CustomMessage | BashExecutionMessage): string { return appendMessageEntry(this, message); }
	appendThinkingLevelChange(thinkingLevel: string): string { return appendThinkingLevelChangeEntry(this, thinkingLevel); }
	appendModelChange(provider: string, modelId: string): string { return appendModelChangeEntry(this, provider, modelId); }
	appendCompaction<T = unknown>(summary: string, firstKeptEntryId: string, tokensBefore: number, details?: T, fromHook?: boolean): string {
		return appendCompactionEntry(this, summary, firstKeptEntryId, tokensBefore, details, fromHook);
	}
	appendCustomEntry(customType: string, data?: unknown): string { return appendCustomEntryData(this, customType, data); }
	appendSessionInfo(name: string): string { return appendSessionInfoEntry(this, name); }

	getSessionName(): string | undefined {
		const entries = this.getEntries();
		for (let i = entries.length - 1; i >= 0; i--) {
			const entry = entries[i];
			if (entry.type === "session_info") return entry.name?.trim() || undefined;
		}
		return undefined;
	}

	appendCustomMessageEntry<T = unknown>(
		customType: string,
		content: string | TextContent[],
		display: boolean,
		details?: T,
	): string {
		return appendCustomMessageEntryData(this, customType, content, display, details);
	}

	getLeafId(): string | null { return this.leafId; }
	getLeafEntry(): SessionEntry | undefined { return this.leafId ? this.byId.get(this.leafId) : undefined; }
	getEntry(id: string): SessionEntry | undefined { return this.byId.get(id); }

	getChildren(parentId: string): SessionEntry[] {
		const children: SessionEntry[] = [];
		for (const entry of this.byId.values()) {
			if (entry.parentId === parentId) children.push(entry);
		}
		return children;
	}

	getLabel(id: string): string | undefined { return this.labelsById.get(id); }
	appendLabelChange(targetId: string, label: string | undefined): string { return appendLabelChangeEntry(this, targetId, label); }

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

	buildSessionContext(): SessionContext { return buildSessionContext(this.getEntries(), this.leafId, this.byId); }
	getHeader(): SessionHeader | null {
		const h = this.fileEntries.find((e) => e.type === "session");
		return h ? (h as SessionHeader) : null;
	}
	getEntries(): SessionEntry[] { return this.fileEntries.filter((e): e is SessionEntry => e.type !== "session"); }

	getTree(): SessionTreeNode[] {
		const entries = this.getEntries();
		const nodeMap = new Map<string, SessionTreeNode>();
		const roots: SessionTreeNode[] = [];

		for (const entry of entries) {
			const label = this.labelsById.get(entry.id);
			const labelTimestamp = this.labelTimestampsById.get(entry.id);
			nodeMap.set(entry.id, { entry, children: [], label, labelTimestamp });
		}

		for (const entry of entries) {
			const node = nodeMap.get(entry.id)!;
			if (entry.parentId === null || entry.parentId === entry.id) {
				roots.push(node);
			} else {
				const parent = nodeMap.get(entry.parentId);
				if (parent) parent.children.push(node);
				else roots.push(node);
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
		if (!this.byId.has(branchFromId)) throw new Error(`Entry ${branchFromId} not found`);
		this.leafId = branchFromId;
	}

	resetLeaf(): void { this.leafId = null; }

	branchWithSummary(branchFromId: string | null, summary: string, details?: unknown, fromHook?: boolean): string {
		return appendBranchWithSummaryEntry(this, branchFromId, summary, details, fromHook);
	}

	createBranchedSession(leafId: string): string | undefined {
		return createBranchedSessionImpl(
			{
				sessionFile: this.sessionFile,
				sessionDir: this.sessionDir,
				cwd: this.cwd,
				persist: this.persist,
				flushed: this.flushed,
				fileEntries: this.fileEntries,
				sessionId: this.sessionId,
				labelsById: this.labelsById,
				labelTimestampsById: this.labelTimestampsById,
				getBranch: (l) => this.getBranch(l),
				getSessionDir: () => this.getSessionDir(),
				_buildIndex: () => this._buildIndex(),
				_rewriteFile: () => this._rewriteFile(),
			},
			leafId,
		);
	}
}
