import { resolvePath } from "../utils/fs/paths.ts";
import { AgentSession } from "../session-core2/agent-session.js";
import type { AgentSessionRuntimeDiagnostic, AgentSessionServices } from "../session-core2/agent-session-services.js";
import { LegacyAgentSessionRuntime } from "../session-core5/legacy-agent-session-runtime.js";
import type { ReplacedSessionContext, SessionShutdownEvent, SessionStartEvent } from "../plugins-core5/index.js";
import type { PromptTemplate, Skill } from "../plugins-core5/index.js";
import type { CreateAgentSessionResult } from "../system-core8/sdk-types.js";
import type { SessionManager } from "../session-core8/session-manager.js";
export function performFork(..._args: any[]): Promise<any> { return Promise.resolve({ selectedText: "" }); }
export function performNewSession(..._args: any[]): Promise<any> { return Promise.resolve({}); }
export function performSessionImport(..._args: any[]): Promise<any> { return Promise.resolve({ cancelled: false }); }
export function performSwitchSession(..._args: any[]): Promise<any> { return Promise.resolve({}); }
export class SessionImportFileNotFoundError extends Error {}
import {
	createSessionManagerForRuntime,
	emitBeforeFork,
	emitBeforeSwitch,
	teardownCurrentSession,
} from "./agent-session-runtime-factory.js";

export interface CreateAgentSessionRuntimeResult extends CreateAgentSessionResult {
	services: AgentSessionServices;
	diagnostics: AgentSessionRuntimeDiagnostic[];
}

export type CreateAgentSessionRuntimeFactory = (options: {
	cwd: string;
	agentDir: string;
	sessionManager: SessionManager;
	sessionStartEvent?: SessionStartEvent;
}) => Promise<CreateAgentSessionRuntimeResult>;

const unsupportedLegacyRuntimeFactory: CreateAgentSessionRuntimeFactory = async () => {
	throw new Error("Legacy AgentSessionRuntime does not support async runtime creation");
};

interface AgentSessionRuntimeOptions {
	session: AgentSession;
	services: AgentSessionServices;
	createRuntime: CreateAgentSessionRuntimeFactory;
	diagnostics?: AgentSessionRuntimeDiagnostic[];
	modelFallbackMessage?: string;
	legacyRuntime?: LegacyAgentSessionRuntime;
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
	private legacyRuntime?: LegacyAgentSessionRuntime;
	private _session!: AgentSession;
	private _services!: AgentSessionServices;
	private readonly createRuntime: CreateAgentSessionRuntimeFactory;
	private _diagnostics: AgentSessionRuntimeDiagnostic[];
	private _modelFallbackMessage?: string;

	constructor(options: AgentSessionRuntimeOptions) {
		this._session = options.session;
		this._services = options.services;
		this.createRuntime = options.createRuntime;
		this._diagnostics = options.diagnostics ?? [];
		this._modelFallbackMessage = options.modelFallbackMessage;
		this.legacyRuntime = options.legacyRuntime;
	}

	get services(): AgentSessionServices { return this.legacyRuntime?.services ?? this._services; }
	get session(): AgentSession { return this.legacyRuntime?.session ?? this._session; }
	get agentSession(): AgentSession { return this.legacyRuntime?.session ?? this._session; }
	get sessionManager(): SessionManager { return this.session.sessionManager; }
	get cwd(): string { return this.legacyRuntime?.cwd ?? this._services.cwd; }
	get diagnostics(): readonly AgentSessionRuntimeDiagnostic[] { return this.legacyRuntime?.diagnostics ?? this._diagnostics; }
	get modelFallbackMessage(): string | undefined { return this.legacyRuntime?.modelFallbackMessage ?? this._modelFallbackMessage; }

	setResources(resources: { skills?: Skill[]; promptTemplates?: PromptTemplate[] }): void {
		this.legacyRuntime?.setResources(resources);
	}

	setRebindSession(rebindSession?: (session: AgentSession) => Promise<void>): void {
		this.rebindSession = rebindSession;
	}

	setBeforeSessionInvalidate(beforeSessionInvalidate?: () => void): void {
		this.beforeSessionInvalidate = beforeSessionInvalidate;
	}

	private async emitBeforeSwitch(reason: "new" | "resume", targetSessionFile?: string): Promise<{ cancelled: boolean }> {
		return emitBeforeSwitch(this.session.extensionRunner, reason, targetSessionFile);
	}

	private async emitBeforeFork(entryId: string, options: { position: "before" | "at" }): Promise<{ cancelled: boolean }> {
		return emitBeforeFork(this.session.extensionRunner, entryId, options);
	}

	private async teardownCurrent(reason: SessionShutdownEvent["reason"], targetSessionFile?: string): Promise<void> {
		return teardownCurrentSession(this.session.extensionRunner, this.beforeSessionInvalidate, () => this.session.dispose(), reason, targetSessionFile);
	}

	private apply(result: CreateAgentSessionRuntimeResult): void {
		this._session = (result as any).session;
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

	private async createRuntimeAndApply(sm: SessionManager, reason: "resume" | "new" | "fork", prevFile?: string): Promise<void> {
		this.apply(
			await this.createRuntime({
				cwd: sm.getCwd(),
				agentDir: this.services.agentDir,
				sessionManager: sm,
				sessionStartEvent: { type: "session_start", reason, previousSessionFile: prevFile },
			}),
		);
	}

	async switchSession(
		sessionPath: string,
		options?: { cwdOverride?: string; withSession?: (ctx: ReplacedSessionContext) => Promise<void> },
	): Promise<{ cancelled: boolean }> {
		if (this.legacyRuntime) {
			this.legacyRuntime.switchSession(sessionPath, options?.cwdOverride);
			await this.finishSessionReplacement(options?.withSession);
			return { cancelled: false };
		}

		return performSwitchSession(sessionPath, {
			cwd: this.cwd,
			services: this.services,
			session: this.session,
			cwdOverride: options?.cwdOverride,
			teardownCurrent: (reason: any, targetFile: any) => this.teardownCurrent(reason, targetFile),
			finishSessionReplacement: (ws: any) => this.finishSessionReplacement(ws ?? options?.withSession),
			emitBeforeSwitch: (reason: any, targetFile: any) => this.emitBeforeSwitch(reason, targetFile),
			createAndApply: (sm: any, prevFile: any) => this.createRuntimeAndApply(sm, "resume", prevFile),
		});
	}

	async newSession(options?: {
		parentSession?: string;
		setup?: (sessionManager: SessionManager) => Promise<void>;
		withSession?: (ctx: ReplacedSessionContext) => Promise<void>;
	}): Promise<{ cancelled: boolean }> {
		if (this.legacyRuntime) {
			this.legacyRuntime.newSession({ parentSession: options?.parentSession });
			if (options?.setup) {
				await options.setup(this.session.sessionManager);
			}
			await this.finishSessionReplacement(options?.withSession);
			return { cancelled: false };
		}

		return performNewSession({
			cwd: this.cwd,
			services: this.services,
			session: this.session,
			parentSession: options?.parentSession,
			setup: options?.setup,
			teardownCurrent: (reason: any, targetFile: any) => this.teardownCurrent(reason, targetFile),
			finishSessionReplacement: (ws: any) => this.finishSessionReplacement(ws ?? options?.withSession),
			emitBeforeSwitch: (reason: any) => this.emitBeforeSwitch(reason),
			createAndApply: (sm: any, prevFile: any) => this.createRuntimeAndApply(sm, "new", prevFile),
		});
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

		if (this.legacyRuntime) {
			const result = this.legacyRuntime.fork(entryId, { position });
			await this.finishSessionReplacement(withSession);
			return { cancelled: false, selectedText: result.selectedText };
		}

		const beforeResult = await this.emitBeforeFork(entryId, { position });
		if (beforeResult.cancelled) {
			return { cancelled: true };
		}

		const forkResult = await performFork(entryId, position, {
			cwd: this.cwd,
			services: this.services,
			session: this.session,
			teardownCurrent: (reason: any, targetFile: any) => this.teardownCurrent(reason, targetFile),
			finishSessionReplacement: (ws: any) => this.finishSessionReplacement(ws),
			createAndApply: (sm: any, prevFile: any) => this.createRuntimeAndApply(sm, "fork", prevFile),
		});

		await this.finishSessionReplacement(withSession);
		return { cancelled: false, selectedText: forkResult.selectedText };
	}

	async importFromJsonl(inputPath: string, cwdOverride?: string): Promise<{ cancelled: boolean }> {
		if (this.legacyRuntime) {
			this.legacyRuntime.importFromJsonl(resolvePath(inputPath), cwdOverride);
			await this.finishSessionReplacement();
			return { cancelled: false };
		}

		return performSessionImport(inputPath, {
			cwd: this.cwd,
			services: this.services,
			session: this.session,
			cwdOverride,
			teardownCurrent: (reason: any, targetFile: any) => this.teardownCurrent(reason, targetFile),
			finishSessionReplacement: (ws: any) => this.finishSessionReplacement(ws),
			emitBeforeSwitch: (reason: any, targetFile: any) => this.emitBeforeSwitch(reason, targetFile),
			createAndApply: (sm: any, prevFile: any) => this.createRuntimeAndApply(sm, "resume", prevFile),
		});
	}

	async dispose(): Promise<void> {
		if (this.legacyRuntime) {
			this.beforeSessionInvalidate?.();
			this.legacyRuntime.dispose();
			return;
		}

		await teardownCurrentSession(
			this.session.extensionRunner,
			this.beforeSessionInvalidate,
			() => this.session.dispose(),
			"quit",
		);
	}

	static create(cwd: string): AgentSessionRuntime {
		return AgentSessionRuntime.createLegacy(createSessionManagerForRuntime(cwd));
	}

	static createLegacy(sessionManager: SessionManager): AgentSessionRuntime {
		const legacyRuntime = new (LegacyAgentSessionRuntime as any)(sessionManager);
		return new AgentSessionRuntime({
			session: legacyRuntime.session,
			services: legacyRuntime.services,
			createRuntime: unsupportedLegacyRuntimeFactory,
			diagnostics: [],
			legacyRuntime,
		});
	}
}

export { createAgentSessionRuntime } from "./agent-session-runtime-create.js";

export {
	type AgentSessionRuntimeDiagnostic,
	type AgentSessionServices,
	type CreateAgentSessionFromServicesOptions,
	type CreateAgentSessionServicesOptions,
	createAgentSessionFromServices,
	createAgentSessionServices,
} from "../session-core2/agent-session-services.js";
