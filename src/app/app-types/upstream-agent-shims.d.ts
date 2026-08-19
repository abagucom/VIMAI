declare module "../../plugins-tool-view/index.js" {
	export interface CustomAgentMessages {}

	export type ThinkingLevel = "off" | "minimal" | "low" | "medium" | "high" | "xhigh";
	export type ToolExecutionMode = "default" | "background" | string;

	export interface AgentToolResult<TDetails = unknown> {
		content: Array<import("@earendil-works/vimai-ai").TextContent | import("@earendil-works/vimai-ai").ImageContent>;
		details?: TDetails;
	}

	export type AgentToolUpdateCallback<TDetails = unknown> = (result: AgentToolResult<TDetails>) => void;

	export interface AgentTool<TParams = unknown, TDetails = unknown> {
		name: string;
		label: string;
		description: string;
		parameters: import("@earendil-works/vimai-ai").TSchema;
		prepareArguments?: (input: unknown) => TParams;
		executionMode?: ToolExecutionMode;
		execute(
			toolCallId: string,
			input: TParams,
			signal?: AbortSignal,
			onUpdate?: AgentToolUpdateCallback<TDetails>,
		): Promise<AgentToolResult<TDetails>>;
	}

	export type AgentMessage =
		| import("@earendil-works/vimai-ai").UserMessage
		| import("@earendil-works/vimai-ai").AssistantMessage
		| import("@earendil-works/vimai-ai").ToolResultMessage
		| CustomAgentMessages[keyof CustomAgentMessages];

	export interface AgentStartEvent {
		type: "agent_start";
	}

	export interface AgentEndEvent {
		type: "agent_end";
		messages: AgentMessage[];
	}

	export interface TurnStartEvent {
		type: "turn_start";
		turnIndex: number;
		timestamp: number;
	}

	export interface TurnEndEvent {
		type: "turn_end";
		turnIndex: number;
		message: AgentMessage;
		toolResults: import("@earendil-works/vimai-ai").ToolResultMessage[];
	}

	export interface MessageStartEvent {
		type: "message_start";
		message: AgentMessage;
	}

	export interface MessageUpdateEvent {
		type: "message_update";
		message: AgentMessage;
		assistantMessageEvent: import("@earendil-works/vimai-ai").AssistantMessageEvent;
	}

	export interface MessageEndEvent {
		type: "message_end";
		message: AgentMessage;
	}

	export interface ToolExecutionStartEvent {
		type: "tool_execution_start";
		toolCallId: string;
		toolName: string;
		args: Record<string, unknown>;
	}

	export interface ToolExecutionUpdateEvent {
		type: "tool_execution_update";
		toolCallId: string;
		toolName: string;
		args: Record<string, unknown>;
		partialResult: AgentToolResult<unknown>;
	}

	export interface ToolExecutionEndEvent {
		type: "tool_execution_end";
		toolCallId: string;
		result: AgentToolResult<unknown>;
		isError: boolean;
	}

	export type AgentEvent =
		| AgentStartEvent
		| AgentEndEvent
		| TurnStartEvent
		| TurnEndEvent
		| MessageStartEvent
		| MessageUpdateEvent
		| MessageEndEvent
		| ToolExecutionStartEvent
		| ToolExecutionUpdateEvent
		| ToolExecutionEndEvent;

	export interface AgentState {
		messages: AgentMessage[];
		model?: import("@earendil-works/vimai-ai").Model<any>;
		thinkingLevel: ThinkingLevel;
		isStreaming: boolean;
		systemPrompt: string;
		tools: AgentTool[];
		[key: string]: unknown;
	}

	export type StreamFn = (
		model: import("@earendil-works/vimai-ai").Model<any>,
		context: import("@earendil-works/vimai-ai").Context,
		options?: import("@earendil-works/vimai-ai").SimpleStreamOptions,
	) =>
		| import("@earendil-works/vimai-ai").AssistantMessageEventStream
		| Promise<import("@earendil-works/vimai-ai").AssistantMessageEventStream>;

	export interface AgentConstructorOptions {
		initialState?: Partial<AgentState>;
		state?: Partial<AgentState>;
		streamFn?: StreamFn;
		convertToLlm?: (messages: AgentMessage[]) => import("@earendil-works/vimai-ai").Message[];
		onPayload?: (payload: Record<string, unknown>, model: import("@earendil-works/vimai-ai").Model<any>) => Promise<unknown> | unknown;
		onResponse?: (response: { status: number; headers: Record<string, string> }, model: import("@earendil-works/vimai-ai").Model<any>) => Promise<void> | void;
		sessionId?: string;
		transformContext?: (messages: AgentMessage[]) => Promise<AgentMessage[]> | AgentMessage[];
		steeringMode?: "all" | "one-at-a-time";
		followUpMode?: "all" | "one-at-a-time";
		transport?: import("@earendil-works/vimai-ai").Transport;
		thinkingBudgets?: unknown;
		maxRetryDelayMs?: number;
		[key: string]: unknown;
	}

	export class Agent {
		constructor(options?: AgentConstructorOptions);
		state: AgentState;
		streamFn?: StreamFn;
		beforeToolCall?: (context: { toolCall: { id: string; name: string }; args: Record<string, unknown> }) => Promise<unknown> | unknown;
		afterToolCall?: (context: {
			toolCall: { id: string; name: string };
			args: Record<string, unknown>;
			result: AgentToolResult<unknown>;
			isError: boolean;
		}) => Promise<unknown> | unknown;
		steeringMode: "all" | "one-at-a-time";
		followUpMode: "all" | "one-at-a-time";
		signal: AbortSignal;
		transport?: import("@earendil-works/vimai-ai").Transport;
		subscribe(listener: (event: AgentEvent) => Promise<void> | void): () => void;
		prompt(messages: AgentMessage[] | AgentMessage | string): Promise<void>;
		continue(): Promise<void>;
		steer(message: AgentMessage | string): void;
		followUp(message: AgentMessage | string): void;
		clearAllQueues(): void;
		abort(): void;
		waitForIdle(): Promise<void>;
		hasQueuedMessages(): boolean;
	}

	export interface AgentStateLike {
		messages: AgentMessage[];
	}

	export function uuidv7(): string;
}
