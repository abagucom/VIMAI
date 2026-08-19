import type {
	AssistantMessage,
	Model,
	ThinkingLevel,
	ToolResultMessage,
} from "@earendil-works/vimai-ai";
import type { AgentEvent } from "../index.ts";
import type { AgentMessage } from "../agent-core/types.ts";
import type {
	CompactionEntry,
	SessionTreeEntry,
} from "./types-session.js";

export interface Skill {
	name: string;
	description: string;
	content?: string;
	filePath: string;
	disableModelInvocation?: boolean;
	baseDir?: string;
	[key: string]: any;
}

export interface PromptTemplate {
	name: string;
	description?: string;
	content: string;
	filePath?: string;
	[key: string]: any;
}

export interface QueueUpdateEvent {
	type: "queue_update";
	steerMessages?: AgentMessage[];
	followUpMessages?: AgentMessage[];
	steer?: AgentMessage[];
	followUp?: AgentMessage[];
	[key: string]: any;
}

export interface SavePointEvent {
	type: "savepoint" | "save_point";
	[key: string]: any;
}

export interface AbortEvent {
	type: "abort";
	reason?: string;
	clearedSteer?: any;
	[key: string]: any;
}

export interface SettledEvent {
	type: "settled";
	nextTurnCount?: number;
	[key: string]: any;
}

export interface BeforeAgentStartEvent<
	TSkill extends Skill = Skill,
	TPromptTemplate extends PromptTemplate = PromptTemplate,
> {
	type: "before_agent_start";
	skills?: TSkill[];
	promptTemplates?: TPromptTemplate[];
	systemPrompt?: string;
	prompt?: string;

	setSystemPrompt?(prompt: string): void;
	addSkill?(skill: TSkill): void;
	addPromptTemplate?(template: TPromptTemplate): void;
	[key: string]: any;
}

export interface ContextEvent {
	type: "context";
	messages?: AgentMessage[];
	thinkingLevel?: ThinkingLevel;

	addMessage?(message: AgentMessage): void;
	[key: string]: any;
}

export interface BeforeProviderRequestEvent {
	type: "before_provider_request";
	model?: Model<any>;
	messages?: AgentMessage[];
	streamOptions?: any;

	addMessage?(message: AgentMessage): void;
	[key: string]: any;
}

export interface BeforeProviderPayloadEvent {
	type: "before_provider_payload";
	payload?: Record<string, unknown>;
	messages?: AgentMessage[];

	setPayload?(payload: Record<string, unknown>): void;
	[key: string]: any;
}

export interface AfterProviderResponseEvent {
	type: "after_provider_response";
	response?: any;

	setResponse?(response: AssistantMessage): void;
	[key: string]: any;
}

export interface ToolCallEvent {
	type: "tool_call";
	toolName?: string;
	args?: Record<string, unknown>;
	toolCallId?: string;
	[key: string]: any;
}

export interface ToolResultEvent {
	type: "tool_result";
	toolName?: string;
	toolCallId?: string;
	result?: ToolResultMessage<any>;
	[key: string]: any;
}

export interface SessionBeforeCompactEvent {
	type: "session_before_compact";
	compactionEntry?: CompactionEntry;
	preparation?: any;
	[key: string]: any;
}

export interface SessionCompactEvent {
	type: "session_compact";
	compactionEntry?: CompactionEntry;
	fromHook?: boolean;
	[key: string]: any;
}

export interface SessionBeforeTreeEvent {
	type: "session_before_tree";
	treeEntry?: SessionTreeEntry;
	preparation?: any;
	[key: string]: any;
}

export interface SessionTreeEvent {
	type: "session_tree";
	treeEntry?: SessionTreeEntry;
	newLeafId?: string | null;
	oldLeafId?: string | null;
	[key: string]: any;
}

export interface ModelSelectEvent {
	type: "model_select";
	model?: Model<any>;
	previousModel?: Model<any>;
	[key: string]: any;
}

export interface ThinkingLevelSelectEvent {
	type: "thinking_level_select";
	level?: ThinkingLevel;
	previousLevel?: ThinkingLevel;
	[key: string]: any;
}

export interface ResourcesUpdateEvent<
	TSkill extends Skill = Skill,
	TPromptTemplate extends PromptTemplate = PromptTemplate,
> {
	type: "resources_update";
	skills?: TSkill[];
	promptTemplates?: TPromptTemplate[];
	resources?: any;
	[key: string]: any;
}

export type AgentEndEvent = any;
export type AgentStartEvent = any;
export type BeforeAgentStartEventResult = any;
export type BeforeProviderRequestEventResult = any;
export type ContextEventResult = any;
export type InputEvent = any;
export type InputEventResult = any;
export type MessageEndEventResult = any;
export type ResourcesDiscoverEvent = any;
export type ResourcesDiscoverResult = any;
export type SessionBeforeForkEvent = any;
export type SessionBeforeForkResult = any;
export type SessionBeforeSwitchEvent = any;
export type SessionBeforeSwitchResult = any;
export type SessionBeforeCompactResult = any;
export type SessionBeforeTreeResult = any;
export type ToolCallEventResult = any;
export type ToolExecutionEndEvent = any;
export type ToolExecutionStartEvent = any;
export type ToolExecutionUpdateEvent = any;
export type ToolResultEventResult = any;
export type UserBashEvent = any;
export type UserBashEventResult = any;

export type AgentHarnessStreamOptions = any;
export type AgentHarnessResources<TSkill = Skill, TPromptTemplate = PromptTemplate> = any;
export type AgentHarnessStreamOptionsPatch = any;
export type AgentHarnessPhase = any;
export type PendingSessionWrite = any;

export type AgentHarnessOwnEvent<
	TSkill extends Skill = Skill,
	TPromptTemplate extends PromptTemplate = PromptTemplate,
> =
	| QueueUpdateEvent
	| SavePointEvent
	| AbortEvent
	| SettledEvent
	| BeforeAgentStartEvent<TSkill, TPromptTemplate>
	| ContextEvent
	| BeforeProviderRequestEvent
	| BeforeProviderPayloadEvent
	| AfterProviderResponseEvent
	| ToolCallEvent
	| ToolResultEvent
	| SessionBeforeCompactEvent
	| SessionCompactEvent
	| SessionBeforeTreeEvent
	| SessionTreeEvent
	| ModelSelectEvent
	| ThinkingLevelSelectEvent
	| ResourcesUpdateEvent<TSkill, TPromptTemplate>;

export type AgentHarnessEvent<TSkill extends Skill = Skill, TPromptTemplate extends PromptTemplate = PromptTemplate> =
	| AgentEvent
	| AgentHarnessOwnEvent<TSkill, TPromptTemplate>;
