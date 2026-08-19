import type {
	AgentHarnessEvent, AgentHarnessEventResultMap, AgentHarnessOptions,
	AgentHarnessOwnEvent, AgentHarnessPhase, AgentHarnessResources, AgentHarnessStreamOptions,
	AgentMessage, AgentTool, AssistantMessage, ExecutionEnv, Model, NavigateTreeResult,
	PendingSessionWrite, PromptTemplate, QueueMode, Session, Skill, ThinkingLevel, UserMessage,
} from "../agent-core/types.js";
import { AgentHarnessError, toError } from "../agent-core/types.js";
import { formatPromptTemplateInvocation } from "../harness-prompts/prompt-templates.js";
import { formatSkillInvocation } from "../harness-prompts/skills.js";
import { cloneStreamOptions, createUserMessage, normalizeHarnessError, type AgentHarnessHandler, type AgentHarnessTurnState } from "./agent-harness-utils.js";
import { emitOwn, emitQueueUpdate } from "../harness-output-stream/agent-harness-events.js";
import { runCompaction, runNavigateTree } from "../harness-output-stream/agent-harness-tree.js";
import { createTurnState, executeTurn } from "./agent-harness-turn.js";

export * from "./agent-harness-utils.js";
export * from "../harness-output-stream/agent-harness-events.js";

export class AgentHarness<
	TSkill extends Skill = Skill,
	TPromptTemplate extends PromptTemplate = PromptTemplate,
	TTool extends AgentTool = AgentTool,
> {
	readonly env: ExecutionEnv;
	private session: Session;
	private phase: AgentHarnessPhase = "idle";
	private runAbortController?: AbortController;
	private runPromise?: Promise<void>;
	private pendingSessionWrites: PendingSessionWrite[] = [];
	private model: Model<any>;
	private thinkingLevel: ThinkingLevel;
	private systemPrompt: AgentHarnessOptions<TSkill, TPromptTemplate, TTool>["systemPrompt"];
	private streamOptions: AgentHarnessStreamOptions;
	private getApiKeyAndHeaders?: AgentHarnessOptions["getApiKeyAndHeaders"];
	private resources: AgentHarnessResources<TSkill, TPromptTemplate>;
	private tools = new Map<string, TTool>();
	private activeToolNames: string[];
	private steerQueue: UserMessage[] = [];
	private steeringQueueMode: QueueMode;
	private followUpQueue: UserMessage[] = [];
	private followUpQueueMode: QueueMode;
	private nextTurnQueue: AgentMessage[] = [];
	private handlers = new Map<string, Set<AgentHarnessHandler>>();

	constructor(options: AgentHarnessOptions<TSkill, TPromptTemplate, TTool>) {
		this.env = options.env;
		this.session = options.session;
		this.resources = options.resources ?? {};
		this.streamOptions = cloneStreamOptions(options.streamOptions);
		this.systemPrompt = options.systemPrompt;
		this.getApiKeyAndHeaders = options.getApiKeyAndHeaders;
		for (const tool of options.tools ?? []) this.tools.set(tool.name, tool);
		this.model = options.model;
		this.thinkingLevel = (options.thinkingLevel ?? "off") as ThinkingLevel;
		this.activeToolNames = options.activeToolNames ?? (options.tools ?? []).map((tool: any) => tool.name);
		this.steeringQueueMode = options.steeringMode ?? "one-at-a-time";
		this.followUpQueueMode = options.followUpMode ?? "one-at-a-time";
	}

	private async emitQueueUpdate(): Promise<void> {
		await emitQueueUpdate<TSkill, TPromptTemplate>(this.handlers, this.steerQueue, this.followUpQueue, this.nextTurnQueue);
	}

	private startRunPromise(): () => void {
		let finish = () => {};
		this.runPromise = new Promise<void>((resolve) => { finish = resolve; });
		return () => { this.runPromise = undefined; finish(); };
	}

	private async createTurnState(): Promise<AgentHarnessTurnState<TSkill, TPromptTemplate, TTool>> {
		return createTurnState(this.session, this.env, this.model, this.thinkingLevel, this.tools, this.activeToolNames, this.streamOptions, this.systemPrompt, this.resources);
	}

	private async executeTurn(turnState: AgentHarnessTurnState<TSkill, TPromptTemplate, TTool>, text: string): Promise<AssistantMessage> {
		return executeTurn(
			this.session, this.handlers, this.pendingSessionWrites, this.steerQueue, this.followUpQueue,
			this.nextTurnQueue, this.steeringQueueMode, this.followUpQueueMode, this.getApiKeyAndHeaders,
			(p) => { this.phase = p; }, (ac) => { this.runAbortController = ac; }, turnState, text,
			async () => this.createTurnState(),
		);
	}

	private validateToolNames(toolNames: string[], tools: Map<string, TTool> = this.tools): void {
		const missing = toolNames.filter((name) => !tools.has(name));
		if (missing.length > 0) throw new AgentHarnessError("invalid_argument", `Unknown tool(s): ${missing.join(", ")}`);
	}

	async prompt(text: string): Promise<AssistantMessage> {
		if (this.phase !== "idle") throw new AgentHarnessError("busy", "AgentHarness is busy");
		this.phase = "turn";
		const finishRunPromise = this.startRunPromise();
		try { const turnState = await this.createTurnState(); return await this.executeTurn(turnState, text); }
		catch (error) { this.phase = "idle"; throw normalizeHarnessError(error, "unknown"); }
		finally { finishRunPromise(); }
	}

	async skill(name: string, additionalInstructions?: string): Promise<AssistantMessage> {
		if (this.phase !== "idle") throw new AgentHarnessError("busy", "AgentHarness is busy");
		this.phase = "turn";
		const finishRunPromise = this.startRunPromise();
		try {
			const turnState = await this.createTurnState();
			const skill = (turnState.resources.skills ?? []).find((candidate: any) => candidate.name === name);
			if (!skill) throw new AgentHarnessError("invalid_argument", `Unknown skill: ${name}`);
			return await this.executeTurn(turnState, formatSkillInvocation(skill, additionalInstructions));
		} catch (error) { this.phase = "idle"; throw normalizeHarnessError(error, "unknown"); }
		finally { finishRunPromise(); }
	}

	async promptFromTemplate(name: string, args: string[] = []): Promise<AssistantMessage> {
		if (this.phase !== "idle") throw new AgentHarnessError("busy", "AgentHarness is busy");
		this.phase = "turn";
		const finishRunPromise = this.startRunPromise();
		try {
			const turnState = await this.createTurnState();
			const template = (turnState.resources.promptTemplates ?? []).find((candidate: any) => candidate.name === name);
			if (!template) throw new AgentHarnessError("invalid_argument", `Unknown prompt template: ${name}`);
			return await this.executeTurn(turnState, formatPromptTemplateInvocation(template, args));
		} catch (error) { this.phase = "idle"; throw normalizeHarnessError(error, "unknown"); }
		finally { finishRunPromise(); }
	}

	async steer(text: string): Promise<void> {
		if (this.phase === "idle") throw new AgentHarnessError("invalid_state", "Cannot steer while idle");
		this.steerQueue.push(createUserMessage(text));
		await this.emitQueueUpdate();
	}

	async followUp(text: string): Promise<void> {
		if (this.phase === "idle") throw new AgentHarnessError("invalid_state", "Cannot follow up while idle");
		this.followUpQueue.push(createUserMessage(text));
		await this.emitQueueUpdate();
	}

	async nextTurn(text: string): Promise<void> {
		this.nextTurnQueue.push(createUserMessage(text));
		await this.emitQueueUpdate();
	}

	async appendMessage(message: AgentMessage): Promise<void> {
		try {
			if (this.phase === "idle") await this.session.appendMessage(message);
			else this.pendingSessionWrites.push({ type: "message", message });
		} catch (error) { throw normalizeHarnessError(error, "session"); }
	}

	async compact(customInstructions?: string): Promise<{ summary: string; firstKeptEntryId: string; tokensBefore: number; details?: unknown }> {
		if (this.phase !== "idle") throw new AgentHarnessError("busy", "compact() requires idle harness");
		this.phase = "compaction";
		try {
			return await runCompaction<TSkill, TPromptTemplate>(this.session, this.model, this.thinkingLevel, this.handlers, this.getApiKeyAndHeaders, customInstructions);
		} catch (error) { throw normalizeHarnessError(error, "compaction"); }
		finally { this.phase = "idle"; }
	}

	async navigateTree(targetId: string, options?: { summarize?: boolean; customInstructions?: string; replaceInstructions?: boolean; label?: string }): Promise<NavigateTreeResult> {
		if (this.phase !== "idle") throw new AgentHarnessError("busy", "navigateTree() requires idle harness");
		this.phase = "branch_summary";
		try {
			return await runNavigateTree<TSkill, TPromptTemplate>(this.session, this.model, this.handlers, this.getApiKeyAndHeaders, targetId, options);
		} catch (error) { throw normalizeHarnessError(error, "branch_summary"); }
		finally { this.phase = "idle"; }
	}

	getModel(): Model<any> { return this.model; }
	getThinkingLevel(): ThinkingLevel { return this.thinkingLevel; }

	async setModel(model: Model<any>): Promise<void> {
		try {
			const previousModel = this.model;
			if (this.phase === "idle") await this.session.setModel({ provider: model.provider, modelId: model.id });
			else this.pendingSessionWrites.push({ type: "model_change", provider: model.provider, modelId: model.id });
			this.model = model;
			await emitOwn<TSkill, TPromptTemplate>(this.handlers, { type: "model_select", model, previousModel, source: "set" });
		} catch (error) { throw normalizeHarnessError(error, "session"); }
	}

	async setThinkingLevel(level: ThinkingLevel): Promise<void> {
		try {
			const previousLevel = this.thinkingLevel;
			if (this.phase === "idle") await this.session.appendCustomEntry("thinking_level_change", { thinkingLevel: level });
			else this.pendingSessionWrites.push({ type: "thinking_level_change", thinkingLevel: level });
			this.thinkingLevel = level;
			await emitOwn<TSkill, TPromptTemplate>(this.handlers, { type: "thinking_level_select", level: level as any, previousLevel: previousLevel as any });
		} catch (error) { throw normalizeHarnessError(error, "session"); }
	}

	async setActiveTools(toolNames: string[]): Promise<void> {
		try {
			this.validateToolNames(toolNames);
			this.activeToolNames = [...toolNames];
		} catch (error) { throw normalizeHarnessError(error, "invalid_argument"); }
	}

	getSteeringMode(): QueueMode { return this.steeringQueueMode; }
	async setSteeringMode(mode: QueueMode): Promise<void> { this.steeringQueueMode = mode; }

	getFollowUpMode(): QueueMode { return this.followUpQueueMode; }
	async setFollowUpMode(mode: QueueMode): Promise<void> { this.followUpQueueMode = mode; }

	getResources(): AgentHarnessResources<TSkill, TPromptTemplate> {
		return { skills: this.resources.skills?.slice(), promptTemplates: this.resources.promptTemplates?.slice() };
	}

	async setResources(resources: AgentHarnessResources<TSkill, TPromptTemplate>): Promise<void> {
		const previousResources = this.getResources();
		this.resources = { skills: resources.skills?.slice(), promptTemplates: resources.promptTemplates?.slice() };
		await emitOwn<TSkill, TPromptTemplate>(this.handlers, { type: "resources_update", resources: this.getResources(), previousResources });
	}

	getStreamOptions(): AgentHarnessStreamOptions { return cloneStreamOptions(this.streamOptions); }
	async setStreamOptions(streamOptions: AgentHarnessStreamOptions): Promise<void> { this.streamOptions = cloneStreamOptions(streamOptions); }

	async setTools(tools: TTool[], activeToolNames?: string[]): Promise<void> {
		try {
			const nextTools = new Map(tools.map((tool) => [tool.name, tool]));
			const nextActiveToolNames = activeToolNames ? [...activeToolNames] : this.activeToolNames;
			this.validateToolNames(nextActiveToolNames, nextTools);
			this.tools = nextTools;
			this.activeToolNames = [...nextActiveToolNames];
		} catch (error) { throw normalizeHarnessError(error, "invalid_argument"); }
	}

	async abort(): Promise<{ clearedSteer: UserMessage[]; clearedFollowUp: UserMessage[] }> {
		const clearedSteer = [...this.steerQueue];
		const clearedFollowUp = [...this.followUpQueue];
		this.steerQueue = [];
		this.followUpQueue = [];
		this.runAbortController?.abort();
		const errors: Error[] = [];
		try { await this.emitQueueUpdate(); } catch (error) { errors.push(toError(error)); }
		try { await this.waitForIdle(); } catch (error) { errors.push(toError(error)); }
		try { await emitOwn<TSkill, TPromptTemplate>(this.handlers, { type: "abort", clearedSteer, clearedFollowUp }); } catch (error) { errors.push(toError(error)); }
		if (errors.length > 0) {
			const cause = errors.length === 1 ? errors[0]! : new AggregateError(errors, "Abort completed with errors");
			throw normalizeHarnessError(cause, "hook");
		}
		return { clearedSteer, clearedFollowUp };
	}

	async waitForIdle(): Promise<void> { await this.runPromise; }

	subscribe(listener: (event: AgentHarnessEvent<TSkill, TPromptTemplate>, signal?: AbortSignal) => Promise<void> | void): () => void {
		const handlers = this.handlers.get("*") ?? new Set();
		if (!this.handlers.has("*")) this.handlers.set("*", handlers);
		handlers.add(listener as AgentHarnessHandler);
		return () => handlers.delete(listener as AgentHarnessHandler);
	}

	on<TType extends keyof AgentHarnessEventResultMap>(
		type: TType,
		handler: (event: Extract<AgentHarnessOwnEvent, { type: TType }>) => Promise<AgentHarnessEventResultMap[TType]> | AgentHarnessEventResultMap[TType],
	): () => void {
		const key = String(type);
		const handlers = this.handlers.get(key) ?? new Set();
		if (!this.handlers.has(key)) this.handlers.set(key, handlers);
		handlers.add(handler as AgentHarnessHandler);
		return () => handlers.delete(handler as AgentHarnessHandler);
	}
}
