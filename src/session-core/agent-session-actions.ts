import { copyFileSync, existsSync, mkdirSync } from "node:fs";
import { basename, join, resolve } from "node:path";
import { resolvePath } from "../utils/fs/paths.ts";
import type { AgentSession } from "../session-branching/agent-session.js";
import type { AgentSessionServices } from "../session-branching/agent-session-services.js";
import type { ReplacedSessionContext } from "../plugins-tool-view/index.js";
import { SessionImportFileNotFoundError } from "../session-pty/session-import-error.js";
import { assertSessionCwdExists } from "../session-pty/session-cwd.js";
import { SessionManager } from "../session-storage-io/session-manager.js";

export { SessionImportFileNotFoundError };

export function extractUserMessageText(content: string | Array<{ type: string; text?: string }>): string {
	if (typeof content === "string") {
		return content;
	}

	return content
		.filter((part): part is { type: "text"; text: string } => part.type === "text" && typeof part.text === "string")
		.map((part) => part.text)
		.join("");
}

export interface SessionSwitchHelperOptions {
	cwd: string;
	services: AgentSessionServices;
	session: AgentSession;
	teardownCurrent: (reason: "new" | "resume" | "fork", targetSessionFile?: string) => Promise<void>;
	finishSessionReplacement: (withSession?: (ctx: ReplacedSessionContext) => Promise<void>) => Promise<void>;
}

export async function performSwitchSession(
	sessionPath: string,
	options: SessionSwitchHelperOptions & {
		cwdOverride?: string;
		emitBeforeSwitch: (reason: "resume", targetSessionFile: string) => Promise<{ cancelled: boolean }>;
		createAndApply: (sessionManager: SessionManager, previousSessionFile: string | undefined) => Promise<void>;
	},
): Promise<{ cancelled: boolean }> {
	const beforeResult = await options.emitBeforeSwitch("resume", sessionPath);
	if (beforeResult.cancelled) {
		return beforeResult;
	}

	const previousSessionFile = options.session.sessionFile;
	const sessionManager = SessionManager.open(sessionPath, undefined, options.cwdOverride);
	(assertSessionCwdExists as any)(options.cwd);
	await options.teardownCurrent("resume", sessionManager.getSessionFile());
	await options.createAndApply(sessionManager, previousSessionFile);
	await options.finishSessionReplacement();
	return { cancelled: false };
}

export async function performNewSession(
	options: SessionSwitchHelperOptions & {
		parentSession?: string;
		setup?: (sessionManager: SessionManager) => Promise<void>;
		emitBeforeSwitch: (reason: "new") => Promise<{ cancelled: boolean }>;
		createAndApply: (sessionManager: SessionManager, previousSessionFile: string | undefined) => Promise<void>;
	},
): Promise<{ cancelled: boolean }> {
	const beforeResult = await options.emitBeforeSwitch("new");
	if (beforeResult.cancelled) {
		return beforeResult;
	}

	const previousSessionFile = options.session.sessionFile;
	const sessionDir = options.session.sessionManager.getSessionDir();
	const sessionManager = SessionManager.create(options.cwd, sessionDir);
	if (options.parentSession) {
		sessionManager.newSession({ parentSession: options.parentSession });
	}

	await options.teardownCurrent("new", sessionManager.getSessionFile());
	await options.createAndApply(sessionManager, previousSessionFile);
	if (options.setup) {
		await options.setup(options.session.sessionManager);
		options.session.agent.state.messages = options.session.sessionManager.buildSessionContext().messages;
	}
	await options.finishSessionReplacement();
	return { cancelled: false };
}

export async function performFork(
	entryId: string,
	position: "before" | "at",
	options: SessionSwitchHelperOptions & {
		createAndApply: (sessionManager: SessionManager, previousSessionFile: string | undefined) => Promise<void>;
	},
): Promise<{ selectedText?: string }> {
	let targetLeafId: string | null;
	let selectedText: string | undefined;

	const selectedEntry = options.session.sessionManager.getEntry(entryId);
	if (!selectedEntry) {
		throw new Error("Invalid entry ID for forking");
	}

	if (position === "at") {
		targetLeafId = selectedEntry.id;
	} else {
		if (selectedEntry.type !== "message" || selectedEntry.message.role !== "user") {
			throw new Error("Invalid entry ID for forking");
		}
		targetLeafId = selectedEntry.parentId;
		selectedText = extractUserMessageText(selectedEntry.message.content);
	}

	const previousSessionFile = options.session.sessionFile;
	if (options.session.sessionManager.isPersisted()) {
		const currentSessionFile = options.session.sessionFile;
		if (!currentSessionFile) {
			throw new Error("Persisted session is missing a session file");
		}
		const sessionDir = options.session.sessionManager.getSessionDir();
		if (!targetLeafId) {
			const sessionManager = SessionManager.create(options.cwd, sessionDir);
			sessionManager.newSession({ parentSession: currentSessionFile });
			await options.teardownCurrent("fork", sessionManager.getSessionFile());
			await options.createAndApply(sessionManager, previousSessionFile);
			return { selectedText };
		}

		const sessionManager = SessionManager.open(currentSessionFile, sessionDir);
		const forkedSessionPath = sessionManager.createBranchedSession(targetLeafId);
		if (!forkedSessionPath) {
			throw new Error("Failed to create forked session");
		}
		await options.teardownCurrent("fork", sessionManager.getSessionFile());
		await options.createAndApply(sessionManager, previousSessionFile);
		return { selectedText };
	}

	const sessionManager = options.session.sessionManager;
	if (!targetLeafId) {
		sessionManager.newSession({ parentSession: options.session.sessionFile });
	} else {
		sessionManager.createBranchedSession(targetLeafId);
	}
	await options.teardownCurrent("fork", sessionManager.getSessionFile());
	await options.createAndApply(sessionManager, previousSessionFile);
	return { selectedText };
}

export async function performSessionImport(
	inputPath: string,
	options: SessionSwitchHelperOptions & {
		cwdOverride?: string;
		emitBeforeSwitch: (reason: "resume", targetSessionFile: string) => Promise<{ cancelled: boolean }>;
		createAndApply: (sessionManager: SessionManager, previousSessionFile: string | undefined) => Promise<void>;
	},
): Promise<{ cancelled: boolean }> {
	const resolvedPath = resolvePath(inputPath);
	if (!existsSync(resolvedPath)) {
		throw new SessionImportFileNotFoundError(resolvedPath);
	}

	const sessionDir = options.session.sessionManager.getSessionDir() || join(options.cwd, ".vimai", "sessions");
	if (sessionDir && !existsSync(sessionDir)) {
		mkdirSync(sessionDir, { recursive: true });
	}

	const destinationPath = join(sessionDir, basename(resolvedPath));
	const beforeResult = await options.emitBeforeSwitch("resume", destinationPath);
	if (beforeResult.cancelled) {
		return beforeResult;
	}

	const previousSessionFile = options.session.sessionFile;
	if (resolve(destinationPath) !== resolvedPath) {
		copyFileSync(resolvedPath, destinationPath);
	}

	const sessionManager = SessionManager.open(destinationPath, sessionDir, options.cwdOverride);
	(assertSessionCwdExists as any)(options.cwd);
	await options.teardownCurrent("resume", sessionManager.getSessionFile());
	await options.createAndApply(sessionManager, previousSessionFile);
	await options.finishSessionReplacement();
	return { cancelled: false };
}
