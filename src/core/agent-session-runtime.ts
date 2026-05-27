import { Agent, type AgentTool } from "@earendil-works/vimai-agent-core";
import { copyFileSync, existsSync, mkdirSync } from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { TOOL_DEFINITIONS, ToolExecutor } from "../../plugins/aicoder/tools/index.js";
import { getAgentDir } from "../config.js";
import { resolvePath } from "../utils/paths.js";
import { AgentSession } from "./agent-session.js";
import { AuthStorage } from "./auth-storage.js";
import type { AgentSessionRuntimeDiagnostic, AgentSessionServices } from "./agent-session-services.js";
import { createExtensionRuntime } from "./extensions/loader.js";
import type { ReplacedSessionContext, SessionShutdownEvent, SessionStartEvent } from "./extensions/index.js";
import { emitSessionShutdownEvent, ExtensionRunner } from "./extensions/runner.js";
import { ModelRegistry } from "./model-registry.js";
import { pluginLog } from "./plugins.js";
import type { PromptTemplate } from "./prompt-templates.js";
import type { ResourceLoader } from "./resource-loader.js";
import type { CreateAgentSessionResult } from "./sdk.js";
import { assertSessionCwdExists, MissingSessionCwdError } from "./session-cwd.js";
import { SessionManager } from "./session-manager.js";
import { SettingsManager } from "./settings-manager.js";
import type { Skill } from "./skills.js";

/**
 * Result returned by runtime creation.
 *
 * The caller gets the created session, its cwd-bound services, and all
 * diagnostics collected during setup.
 */
export interface CreateAgentSessionRuntimeResult extends CreateAgentSessionResult {
	services: AgentSessionServices;
	diagnostics: AgentSessionRuntimeDiagnostic[];
}

/**
 * Creates a full runtime for a target cwd and session manager.
 *
 * The factory closes over process-global fixed inputs, recreates cwd-bound
 * services for the effective cwd, resolves session options against those
 * services, and finally creates the AgentSession.
 */
export type CreateAgentSessionRuntimeFactory = (options: {
	cwd: string;
	agentDir: string;
	sessionManager: SessionManager;
	sessionStartEvent?: SessionStartEvent;
}) => Promise<CreateAgentSessionRuntimeResult>;

/**
 * Thrown when /import references a JSONL file path that does not exist.
 */
export class SessionImportFileNotFoundError extends Error {
	readonly filePath: string;

	constructor(filePath: string) {
		super(`File not found: ${filePath}`);
		this.name = "SessionImportFileNotFoundError";
		this.filePath = filePath;
	}
}

function extractUserMessageText(content: string | Array<{ type: string; text?: string }>): string {
	if (typeof content === "string") {
		return content;
	}

	return content
		.filter((part): part is { type: "text"; text: string } => part.type === "text" && typeof part.text === "string")
		.map((part) => part.text)
		.join("");
}

function createLegacyBaseTools(cwd: string): Record<string, AgentTool> {
	return Object.fromEntries(
		TOOL_DEFINITIONS.map((definition) => {
			const toolName = definition.function.name;
			const tool: AgentTool = {
				name: toolName,
				label: toolName,
				description: definition.function.description,
				parameters: definition.function.parameters,
				execute: async (_toolCallId, params) => {
					const result = await ToolExecutor.execute(cwd, { name: toolName, arguments: params });
					return {
						content: [{ type: "text", text: result }],
						details: undefined,
					};
				},
			};
			return [toolName, tool] satisfies [string, AgentTool];
		}),
	);
}

/**
 * Owns the current AgentSession plus its cwd-bound services.
 *
 * Session replacement methods tear down the current runtime first, then create
 * and apply the next runtime. If creation fails, the error is propagated to the
 * caller. The caller is responsible for user-facing error handling.
 */
export class AgentSessionRuntime {
	private rebindSession?: (session: AgentSession) => Promise<void>;
	private beforeSessionInvalidate?: () => void;
	private legacyMode = false;
	private legacySkills: Skill[] = [];
	private legacyPromptTemplates: PromptTemplate[] = [];
	private _session!: AgentSession;
	private _services!: AgentSessionServices;
	private readonly createRuntime: CreateAgentSessionRuntimeFactory;
	private _diagnostics: AgentSessionRuntimeDiagnostic[];
	private _modelFallbackMessage?: string;

	constructor(sessionManager: SessionManager);
	constructor(
		_session: AgentSession,
		_services: AgentSessionServices,
		createRuntime: CreateAgentSessionRuntimeFactory,
		_diagnostics?: AgentSessionRuntimeDiagnostic[],
		_modelFallbackMessage?: string,
	);
	constructor(
		sessionOrManager: AgentSession | SessionManager,
		services?: AgentSessionServices,
		createRuntime?: CreateAgentSessionRuntimeFactory,
		diagnostics: AgentSessionRuntimeDiagnostic[] = [],
		modelFallbackMessage?: string,
	) {
		if (sessionOrManager instanceof SessionManager) {
			this.legacyMode = true;
			this.createRuntime = async () => {
				throw new Error("Legacy AgentSessionRuntime does not support async runtime creation");
			};
			this._diagnostics = [];
			this.initializeLegacySession(sessionOrManager);
			return;
		}

		if (!services || !createRuntime) {
			throw new Error("AgentSessionRuntime requires runtime services and a factory");
		}

		this._session = sessionOrManager;
		this._services = services;
		this.createRuntime = createRuntime;
		this._diagnostics = diagnostics;
		this._modelFallbackMessage = modelFallbackMessage;
	}

	private initializeLegacySession(sessionManager: SessionManager): void {
		const cwd = sessionManager.getCwd();
		const authStorage = AuthStorage.inMemory();
		const settingsManager = SettingsManager.inMemory();
		const modelRegistry = ModelRegistry.inMemory(authStorage);
		const extensionRuntime = createExtensionRuntime();
		const extensionRunner = new ExtensionRunner([], extensionRuntime, cwd, sessionManager, modelRegistry);
		const resourceLoader: ResourceLoader = {
			getExtensions: () => ({ extensions: [], diagnostics: [], errors: [], runtime: extensionRuntime }),
			getSkills: () => ({ skills: this.legacySkills, diagnostics: [] }),
			getPrompts: () => ({ prompts: this.legacyPromptTemplates, diagnostics: [] }),
			getThemes: () => ({ themes: [], diagnostics: [] }),
			getAgentsFiles: () => ({ agentsFiles: [] }),
			getSystemPrompt: () => undefined,
			getAppendSystemPrompt: () => [],
			extendResources: () => {},
			reload: async () => {},
		};
		const services: AgentSessionServices = {
			cwd,
			agentDir: getAgentDir(),
			authStorage,
			settingsManager,
			modelRegistry,
			resourceLoader,
			diagnostics: [],
		};

		this._session?.dispose();
		this._services = services;
		this._session = new AgentSession({
			agent: new Agent(),
			sessionManager,
			settingsManager,
			cwd,
			resourceLoader,
			modelRegistry,
			baseToolsOverride: createLegacyBaseTools(cwd),
			extensionRunnerRef: { current: extensionRunner },
		});
		this._diagnostics = [];
		this._modelFallbackMessage = undefined;
	}

	get services(): AgentSessionServices {
		return this._services;
	}

	get session(): AgentSession {
		return this._session;
	}

	get agentSession(): AgentSession {
		return this._session;
	}

	get sessionManager(): SessionManager {
		return this._session.sessionManager;
	}

	get cwd(): string {
		return this._services.cwd;
	}

	get diagnostics(): readonly AgentSessionRuntimeDiagnostic[] {
		return this._diagnostics;
	}

	get modelFallbackMessage(): string | undefined {
		return this._modelFallbackMessage;
	}

	setResources(resources: { skills?: Skill[]; promptTemplates?: PromptTemplate[] }): void {
		this.legacySkills = [...(resources.skills ?? [])];
		this.legacyPromptTemplates = [...(resources.promptTemplates ?? [])];
	}

	setRebindSession(rebindSession?: (session: AgentSession) => Promise<void>): void {
		this.rebindSession = rebindSession;
	}

	/**
	 * Set a synchronous callback that runs after `session_shutdown` handlers finish
	 * but before the current session is invalidated.
	 *
	 * This is for host-owned UI teardown that must not yield to the event loop,
	 * such as detaching extension-provided TUI components before the old extension
	 * context becomes stale.
	 */
	setBeforeSessionInvalidate(beforeSessionInvalidate?: () => void): void {
		this.beforeSessionInvalidate = beforeSessionInvalidate;
	}

	private async emitBeforeSwitch(
		reason: "new" | "resume",
		targetSessionFile?: string,
	): Promise<{ cancelled: boolean }> {
		const runner = this.session.extensionRunner;
		if (!runner.hasHandlers("session_before_switch")) {
			return { cancelled: false };
		}

		const result = await runner.emit({
			type: "session_before_switch",
			reason,
			targetSessionFile,
		});
		return { cancelled: result?.cancel === true };
	}

	private async emitBeforeFork(
		entryId: string,
		options: { position: "before" | "at" },
	): Promise<{ cancelled: boolean }> {
		const runner = this.session.extensionRunner;
		if (!runner.hasHandlers("session_before_fork")) {
			return { cancelled: false };
		}

		const result = await runner.emit({
			type: "session_before_fork",
			entryId,
			...options,
		});
		return { cancelled: result?.cancel === true };
	}

	private async teardownCurrent(reason: SessionShutdownEvent["reason"], targetSessionFile?: string): Promise<void> {
		await emitSessionShutdownEvent(this.session.extensionRunner, {
			type: "session_shutdown",
			reason,
			targetSessionFile,
		});
		this.beforeSessionInvalidate?.();
		this.session.dispose();
	}

	private apply(result: CreateAgentSessionRuntimeResult): void {
		this._session = result.session;
		this._services = result.services;
		this._diagnostics = result.diagnostics;
		this._modelFallbackMessage = result.modelFallbackMessage;
	}

	private async finishSessionReplacement(withSession?: (ctx: ReplacedSessionContext) => Promise<void>): Promise<void> {
		if (this.rebindSession) {
			await this.rebindSession(this.session);
		}
		if (withSession) {
			await withSession(this.session.createReplacedSessionContext());
		}
	}

	async switchSession(
		sessionPath: string,
		options?: { cwdOverride?: string; withSession?: (ctx: ReplacedSessionContext) => Promise<void> },
	): Promise<{ cancelled: boolean }> {
		if (this.legacyMode) {
			const sessionManager = SessionManager.open(sessionPath, undefined, options?.cwdOverride);
			this.initializeLegacySession(sessionManager);
			await this.finishSessionReplacement(options?.withSession);
			return { cancelled: false };
		}

		const beforeResult = await this.emitBeforeSwitch("resume", sessionPath);
		if (beforeResult.cancelled) {
			return beforeResult;
		}

		const previousSessionFile = this.session.sessionFile;
		const sessionManager = SessionManager.open(sessionPath, undefined, options?.cwdOverride);
		assertSessionCwdExists(sessionManager, this.cwd);
		await this.teardownCurrent("resume", sessionManager.getSessionFile());
		this.apply(
			await this.createRuntime({
				cwd: sessionManager.getCwd(),
				agentDir: this.services.agentDir,
				sessionManager,
				sessionStartEvent: { type: "session_start", reason: "resume", previousSessionFile },
			}),
		);
		await this.finishSessionReplacement(options?.withSession);
		return { cancelled: false };
	}

	async newSession(options?: {
		parentSession?: string;
		setup?: (sessionManager: SessionManager) => Promise<void>;
		withSession?: (ctx: ReplacedSessionContext) => Promise<void>;
	}): Promise<{ cancelled: boolean }> {
		if (this.legacyMode) {
			const sessionDir = this.session.sessionManager.getSessionDir();
			const sessionManager = SessionManager.create(this.cwd, sessionDir);
			if (options?.parentSession) {
				sessionManager.newSession({ parentSession: options.parentSession });
			}
			this.initializeLegacySession(sessionManager);
			if (options?.setup) {
				await options.setup(this.session.sessionManager);
			}
			await this.finishSessionReplacement(options?.withSession);
			return { cancelled: false };
		}

		const beforeResult = await this.emitBeforeSwitch("new");
		if (beforeResult.cancelled) {
			return beforeResult;
		}

		const previousSessionFile = this.session.sessionFile;
		const sessionDir = this.session.sessionManager.getSessionDir();
		const sessionManager = SessionManager.create(this.cwd, sessionDir);
		if (options?.parentSession) {
			sessionManager.newSession({ parentSession: options.parentSession });
		}

		await this.teardownCurrent("new", sessionManager.getSessionFile());
		this.apply(
			await this.createRuntime({
				cwd: this.cwd,
				agentDir: this.services.agentDir,
				sessionManager,
				sessionStartEvent: { type: "session_start", reason: "new", previousSessionFile },
			}),
		);
		if (options?.setup) {
			await options.setup(this.session.sessionManager);
			this.session.agent.state.messages = this.session.sessionManager.buildSessionContext().messages;
		}
		await this.finishSessionReplacement(options?.withSession);
		return { cancelled: false };
	}

	async fork(
		entryId: string,
		options?:
			| { position?: "before" | "at"; withSession?: (ctx: ReplacedSessionContext) => Promise<void> }
			| "before"
			| "at",
	): Promise<{ cancelled: boolean; selectedText?: string }> {
		const position = typeof options === "string" ? options : options?.position ?? "before";
		const withSession = typeof options === "string" ? undefined : options?.withSession;

		if (this.legacyMode) {
			let targetLeafId: string | null = null;
			let selectedText: string | undefined;

			const selectedEntry = this.session.sessionManager.getEntry(entryId);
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
				if (selectedEntry.message.role === "user") {
					selectedText = extractUserMessageText(selectedEntry.message.content);
				}
			}

			if (this.session.sessionManager.isPersisted()) {
				const currentSessionFile = this.session.sessionFile;
				if (!currentSessionFile) {
					throw new Error("Persisted session is missing a session file");
				}
				const sessionDir = this.session.sessionManager.getSessionDir();
				if (!targetLeafId) {
					const sessionManager = SessionManager.create(this.cwd, sessionDir);
					sessionManager.newSession({ parentSession: currentSessionFile });
					this.initializeLegacySession(sessionManager);
					await this.finishSessionReplacement(withSession);
					return { cancelled: false, selectedText };
				}

				const sessionManager = SessionManager.open(currentSessionFile, sessionDir);
				const forkedSessionPath = sessionManager.createBranchedSession(targetLeafId);
				if (!forkedSessionPath) {
					throw new Error("Failed to create forked session");
				}
				this.initializeLegacySession(sessionManager);
				await this.finishSessionReplacement(withSession);
				return { cancelled: false, selectedText };
			}

			const sessionManager = this.session.sessionManager;
			if (!targetLeafId) {
				sessionManager.newSession({ parentSession: this.session.sessionFile });
			} else {
				sessionManager.createBranchedSession(targetLeafId);
			}
			this.initializeLegacySession(sessionManager);
			await this.finishSessionReplacement(withSession);
			return { cancelled: false, selectedText };
		}

		const beforeResult = await this.emitBeforeFork(entryId, { position });
		if (beforeResult.cancelled) {
			return { cancelled: true };
		}
		let targetLeafId: string | null;
		let selectedText: string | undefined;

		const selectedEntry = this.session.sessionManager.getEntry(entryId);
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

		const previousSessionFile = this.session.sessionFile;
		if (this.session.sessionManager.isPersisted()) {
			const currentSessionFile = this.session.sessionFile;
			if (!currentSessionFile) {
				throw new Error("Persisted session is missing a session file");
			}
			const sessionDir = this.session.sessionManager.getSessionDir();
			if (!targetLeafId) {
				const sessionManager = SessionManager.create(this.cwd, sessionDir);
				sessionManager.newSession({ parentSession: currentSessionFile });
				await this.teardownCurrent("fork", sessionManager.getSessionFile());
				this.apply(
					await this.createRuntime({
						cwd: this.cwd,
						agentDir: this.services.agentDir,
						sessionManager,
						sessionStartEvent: { type: "session_start", reason: "fork", previousSessionFile },
					}),
				);
				await this.finishSessionReplacement(withSession);
				return { cancelled: false, selectedText };
			}

			const sessionManager = SessionManager.open(currentSessionFile, sessionDir);
			const forkedSessionPath = sessionManager.createBranchedSession(targetLeafId);
			if (!forkedSessionPath) {
				throw new Error("Failed to create forked session");
			}
			await this.teardownCurrent("fork", sessionManager.getSessionFile());
			this.apply(
				await this.createRuntime({
					cwd: sessionManager.getCwd(),
					agentDir: this.services.agentDir,
					sessionManager,
					sessionStartEvent: { type: "session_start", reason: "fork", previousSessionFile },
				}),
			);
			await this.finishSessionReplacement(withSession);
			return { cancelled: false, selectedText };
		}

		const sessionManager = this.session.sessionManager;
		if (!targetLeafId) {
			sessionManager.newSession({ parentSession: this.session.sessionFile });
		} else {
			sessionManager.createBranchedSession(targetLeafId);
		}
		await this.teardownCurrent("fork", sessionManager.getSessionFile());
		this.apply(
			await this.createRuntime({
				cwd: this.cwd,
				agentDir: this.services.agentDir,
				sessionManager,
				sessionStartEvent: { type: "session_start", reason: "fork", previousSessionFile },
			}),
		);
		await this.finishSessionReplacement(withSession);
		return { cancelled: false, selectedText };
	}

	/**
	 * Import a session JSONL file and switch runtime state to the imported session.
	 *
	 * @returns `{ cancelled: true }` when cancelled by `session_before_switch`, otherwise `{ cancelled: false }`.
	 * @throws {SessionImportFileNotFoundError} When the input path does not exist.
	 * @throws {MissingSessionCwdError} When the imported session cwd cannot be resolved and no override is provided.
	 */
	async importFromJsonl(inputPath: string, cwdOverride?: string): Promise<{ cancelled: boolean }> {
		const resolvedPath = resolvePath(inputPath);
		if (!existsSync(resolvedPath)) {
			throw new SessionImportFileNotFoundError(resolvedPath);
		}

		if (this.legacyMode) {
			const configuredSessionDir = this.session.sessionManager.getSessionDir();
			const sessionDir = configuredSessionDir || dirname(resolvedPath);
			if (!existsSync(sessionDir)) {
				mkdirSync(sessionDir, { recursive: true });
			}

			const destinationPath = join(sessionDir, basename(resolvedPath));
			if (resolve(destinationPath) !== resolvedPath) {
				copyFileSync(resolvedPath, destinationPath);
			}

			const sessionManager = SessionManager.open(destinationPath, sessionDir, cwdOverride);
			this.initializeLegacySession(sessionManager);
			await this.finishSessionReplacement();
			return { cancelled: false };
		}

		const sessionDir = this.session.sessionManager.getSessionDir();
		if (!existsSync(sessionDir)) {
			mkdirSync(sessionDir, { recursive: true });
		}

		const destinationPath = join(sessionDir, basename(resolvedPath));
		const beforeResult = await this.emitBeforeSwitch("resume", destinationPath);
		if (beforeResult.cancelled) {
			return beforeResult;
		}

		const previousSessionFile = this.session.sessionFile;
		if (resolve(destinationPath) !== resolvedPath) {
			copyFileSync(resolvedPath, destinationPath);
		}

		const sessionManager = SessionManager.open(destinationPath, sessionDir, cwdOverride);
		assertSessionCwdExists(sessionManager, this.cwd);
		await this.teardownCurrent("resume", sessionManager.getSessionFile());
		this.apply(
			await this.createRuntime({
				cwd: sessionManager.getCwd(),
				agentDir: this.services.agentDir,
				sessionManager,
				sessionStartEvent: { type: "session_start", reason: "resume", previousSessionFile },
			}),
		);
		await this.finishSessionReplacement();
		return { cancelled: false };
	}

	async dispose(): Promise<void> {
		if (this.legacyMode) {
			this.beforeSessionInvalidate?.();
			this.session.dispose();
			return;
		}

		await emitSessionShutdownEvent(this.session.extensionRunner, {
			type: "session_shutdown",
			reason: "quit",
		});
		this.beforeSessionInvalidate?.();
		this.session.dispose();
	}

	static create(cwd: string): AgentSessionRuntime {
		let sessionManager = SessionManager.continueRecent(cwd);
		try {
			assertSessionCwdExists(sessionManager, cwd);
		} catch (error) {
			if (error instanceof MissingSessionCwdError) {
				pluginLog("session", error.message);
				sessionManager = SessionManager.create(cwd);
			} else {
				throw error;
			}
		}
		return new AgentSessionRuntime(sessionManager);
	}
}

/**
 * Create the initial runtime from a runtime factory and initial session target.
 *
 * The same factory is stored on the returned AgentSessionRuntime and reused for
 * later /new, /resume, /fork, and import flows.
 */
export async function createAgentSessionRuntime(
	createRuntime: CreateAgentSessionRuntimeFactory,
	options: {
		cwd: string;
		agentDir: string;
		sessionManager: SessionManager;
		sessionStartEvent?: SessionStartEvent;
	},
): Promise<AgentSessionRuntime> {
	assertSessionCwdExists(options.sessionManager, options.cwd);
	const result = await createRuntime(options);
	return new AgentSessionRuntime(
		result.session,
		result.services,
		createRuntime,
		result.diagnostics,
		result.modelFallbackMessage,
	);
}

export {
	type AgentSessionRuntimeDiagnostic,
	type AgentSessionServices,
	type CreateAgentSessionFromServicesOptions,
	type CreateAgentSessionServicesOptions,
	createAgentSessionFromServices,
	createAgentSessionServices,
} from "./agent-session-services.js";
