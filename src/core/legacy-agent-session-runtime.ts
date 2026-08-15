import { Agent, type AgentTool } from "@earendil-works/vimai-agent-core";
import { copyFileSync, existsSync, mkdirSync } from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { getAgentDir } from "../config.js";
import { AgentSession } from "./agent-session/agent-session.js";
import type { AgentSessionRuntimeDiagnostic, AgentSessionServices } from "./agent-session/agent-session-services.js";
import { AuthStorage } from "./auth-storage/auth-storage.js";
import { createExtensionRuntime } from "./extensions/loader.js";
import { ExtensionRunner } from "./extensions/runner/runner.js";
import { ModelRegistry } from "./model-registry/model-registry.js";
import type { PromptTemplate } from "./prompt-templates.js";
import type { ResourceLoader } from "./resource-loader/resource-loader.js";
import { SessionManager } from "./session-manager/session-manager.js";
import { SettingsManager } from "./settings-manager/settings-manager.js";
import type { Skill } from "./skills/skills.js";
import { createAllTools } from "./tools/index.js";

export interface LegacyForkResult {
	selectedText?: string;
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
		Object.values(createAllTools(cwd)).map((tool) => [tool.name, tool] satisfies [string, AgentTool]),
	);
}

export class LegacyAgentSessionRuntime {
	private skills: Skill[] = [];
	private promptTemplates: PromptTemplate[] = [];
	private _session!: AgentSession;
	private _services!: AgentSessionServices;

	constructor(sessionManager: SessionManager) {
		this.replaceSession(sessionManager);
	}

	get session(): AgentSession {
		return this._session;
	}

	get services(): AgentSessionServices {
		return this._services;
	}

	get diagnostics(): readonly AgentSessionRuntimeDiagnostic[] {
		return [];
	}

	get modelFallbackMessage(): string | undefined {
		return undefined;
	}

	get cwd(): string {
		return this.services.cwd;
	}

	setResources(resources: { skills?: Skill[]; promptTemplates?: PromptTemplate[] }): void {
		if (resources.skills !== undefined) {
			this.skills = [...resources.skills];
		}
		if (resources.promptTemplates !== undefined) {
			this.promptTemplates = [...resources.promptTemplates];
		}
	}

	switchSession(sessionPath: string, cwdOverride?: string): void {
		this.replaceSession(SessionManager.open(sessionPath, undefined, cwdOverride));
	}

	newSession(options?: { parentSession?: string }): void {
		const sessionDir = this.session.sessionManager.getSessionDir();
		const sessionManager = SessionManager.create(this.cwd, sessionDir);
		if (options?.parentSession) {
			sessionManager.newSession({ parentSession: options.parentSession });
		}
		this.replaceSession(sessionManager);
	}

	fork(entryId: string, options: { position: "before" | "at" }): LegacyForkResult {
		let targetLeafId: string | null = null;
		let selectedText: string | undefined;

		const selectedEntry = this.session.sessionManager.getEntry(entryId);
		if (!selectedEntry) {
			throw new Error("Invalid entry ID for forking");
		}

		if (options.position === "at") {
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
				this.replaceSession(sessionManager);
				return { selectedText };
			}

			const sessionManager = SessionManager.open(currentSessionFile, sessionDir);
			const forkedSessionPath = sessionManager.createBranchedSession(targetLeafId);
			if (!forkedSessionPath) {
				throw new Error("Failed to create forked session");
			}
			this.replaceSession(sessionManager);
			return { selectedText };
		}

		const sessionManager = this.session.sessionManager;
		if (!targetLeafId) {
			sessionManager.newSession({ parentSession: this.session.sessionFile });
		} else {
			sessionManager.createBranchedSession(targetLeafId);
		}
		this.replaceSession(sessionManager);
		return { selectedText };
	}

	importFromJsonl(resolvedPath: string, cwdOverride?: string): void {
		const configuredSessionDir = this.session.sessionManager.getSessionDir();
		const sessionDir = configuredSessionDir || dirname(resolvedPath);
		if (!existsSync(sessionDir)) {
			mkdirSync(sessionDir, { recursive: true });
		}

		const destinationPath = join(sessionDir, basename(resolvedPath));
		if (resolve(destinationPath) !== resolvedPath) {
			copyFileSync(resolvedPath, destinationPath);
		}

		this.replaceSession(SessionManager.open(destinationPath, sessionDir, cwdOverride));
	}

	dispose(): void {
		this.session.dispose();
	}

	private createState(sessionManager: SessionManager): { session: AgentSession; services: AgentSessionServices } {
		const cwd = sessionManager.getCwd();
		const authStorage = AuthStorage.inMemory();
		const settingsManager = SettingsManager.inMemory();
		const modelRegistry = ModelRegistry.inMemory(authStorage);
		const extensionRuntime = createExtensionRuntime();
		const extensionRunner = new ExtensionRunner([], extensionRuntime, cwd, sessionManager, modelRegistry);
		const resourceLoader: ResourceLoader = {
			getExtensions: () => ({ extensions: [], diagnostics: [], errors: [], runtime: extensionRuntime }),
			getSkills: () => ({ skills: this.skills, diagnostics: [] }),
			getPrompts: () => ({ prompts: this.promptTemplates, diagnostics: [] }),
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

		return {
			session: new AgentSession({
				agent: new Agent(),
				sessionManager,
				settingsManager,
				cwd,
				resourceLoader,
				modelRegistry,
				baseToolsOverride: createLegacyBaseTools(cwd),
				extensionRunnerRef: { current: extensionRunner },
			}),
			services,
		};
	}

	private replaceSession(sessionManager: SessionManager): void {
		this._session?.dispose();
		const state = this.createState(sessionManager);
		this._session = state.session;
		this._services = state.services;
	}
}