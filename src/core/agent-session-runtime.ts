import { existsSync, copyFileSync, mkdirSync } from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { SessionManager } from "./session-manager.js";
import { Agent } from "@earendil-works/vimai-agent-core";
import { AgentSession } from "./agent-session.js";
import { ExtensionRunner } from "./extensions/runner.js";
import { TOOL_DEFINITIONS, ToolExecutor } from "../../plugins/aicoder/tools/index.js";
import { assertSessionCwdExists, MissingSessionCwdError } from "./session-cwd.js";
import { pluginLog } from "./plugins.js";
import type { PromptTemplate } from "./prompt-templates.js";
import type { Skill } from "./skills.js";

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
    private _agentSession: AgentSession | null = null;
    private _extensionRunner: ExtensionRunner | null = null;
    private _skills: Skill[] = [];
    private _promptTemplates: PromptTemplate[] = [];

    constructor(sessionManager: SessionManager) {
        this._sessionManager = sessionManager;
        this._cwd = sessionManager.getCwd();
        this._initializeAgentSession();
    }

    private _initializeAgentSession() {
        if (this._agentSession) {
            this._agentSession.dispose();
        }
        if (this._extensionRunner) {
            // ExtensionRunner doesn't have a dispose method
            this._extensionRunner = null;
        }

        this._extensionRunner = new ExtensionRunner(
            [], // extensions
            {
                flagValues: new Map(),
                pendingProviderRegistrations: [],
                invalidate: () => { },
            } as any, // runtime
            this._cwd,
            this._sessionManager,
            {} as any // modelRegistry
        );
        const baseToolsOverride: Record<string, any> = {};
        for (const def of TOOL_DEFINITIONS) {
            const name = def.function.name;
            baseToolsOverride[name] = {
                name: name,
                description: def.function.description,
                parameters: def.function.parameters,
                execute: async (args: any) => {
                    const result = await ToolExecutor.execute(this._cwd, { name, arguments: args });
                    return { content: [{ type: "text", text: result }] };
                }
            };
        }

        this._agentSession = new AgentSession({
            agent: new Agent(),
            sessionManager: this._sessionManager,
            settingsManager: {
                getImageAutoResize: () => false,
                getShellCommandPrefix: () => "",
                getShellPath: () => "/bin/bash"
            } as any,
            cwd: this._cwd,
            resourceLoader: {
                getExtensions: () => ({
                    extensions: [],
                    diagnostics: [],
                    runtime: { flagValues: new Map(), pendingProviderRegistrations: [], invalidate: () => { } }
                }),
                getPrompts: () => ({ prompts: this._promptTemplates, diagnostics: [] }),
                getSystemPrompt: () => undefined,
                getAppendSystemPrompt: () => [],
                getSkills: () => ({ skills: this._skills, diagnostics: [] }),
                getAgentsFiles: () => ({ agentsFiles: [] }),
                extendResources: () => { },
                reload: async () => { },
            } as any,
            modelRegistry: {} as any,
            baseToolsOverride,
            extensionRunnerRef: { current: this._extensionRunner },
        } as unknown as any);
    }

    get agentSession(): AgentSession | null {
        return this._agentSession;
    }

    get sessionManager(): SessionManager {
        return this._sessionManager;
    }

    get cwd(): string {
        return this._cwd;
    }

    setResources(resources: { skills?: Skill[]; promptTemplates?: PromptTemplate[] }): void {
        const nextSkills = resources.skills ?? [];
        const nextPromptTemplates = resources.promptTemplates ?? [];

        const skillsChanged = this._skills.length !== nextSkills.length
            || this._skills.some((skill, index) => skill.filePath !== nextSkills[index]?.filePath);
        const promptTemplatesChanged = this._promptTemplates.length !== nextPromptTemplates.length
            || this._promptTemplates.some((template, index) => template.filePath !== nextPromptTemplates[index]?.filePath);

        if (!skillsChanged && !promptTemplatesChanged) {
            return;
        }

        this._skills = [...nextSkills];
        this._promptTemplates = [...nextPromptTemplates];
    }

    async switchSession(sessionPath: string, options?: { cwdOverride?: string }): Promise<void> {
        const sessionManager = SessionManager.open(sessionPath, undefined, options?.cwdOverride);
        this._sessionManager = sessionManager;
        this._cwd = sessionManager.getCwd();
        this._initializeAgentSession();
    }

    async newSession(options?: { parentSession?: string }): Promise<void> {
        const sessionDir = this._sessionManager.getSessionDir();
        const sessionManager = SessionManager.create(this._cwd, sessionDir);
        if (options?.parentSession) {
            sessionManager.newSession({ parentSession: options.parentSession });
        }
        this._sessionManager = sessionManager;
        this._cwd = sessionManager.getCwd();
        this._initializeAgentSession();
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
            this._initializeAgentSession();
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
        this._initializeAgentSession();
        return selectedText;
    }

    async importFromJsonl(inputPath: string, cwdOverride?: string): Promise<void> {
        const resolvedPath = resolve(inputPath);
        if (!existsSync(resolvedPath)) {
            throw new SessionImportFileNotFoundError(resolvedPath);
        }

        const configuredSessionDir = this._sessionManager.getSessionDir();
        const sessionDir = configuredSessionDir || dirname(resolvedPath);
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
        this._initializeAgentSession();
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
