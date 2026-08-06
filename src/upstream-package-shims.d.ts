declare module "@earendil-works/vimai-ai" {
	export interface SchemaNode<TValue = unknown> {
		static?: TValue;
		__optional?: boolean;
	}

	export interface OptionalSchemaNode<TValue = unknown> extends SchemaNode<TValue | undefined> {
		__optional: true;
	}

	export type TSchema = SchemaNode<unknown>;
	export type Static<TSchemaValue> = TSchemaValue extends SchemaNode<infer TValue> ? TValue : unknown;
	type OptionalKeys<TProperties extends Record<string, SchemaNode>> = {
		[K in keyof TProperties]-?: TProperties[K] extends OptionalSchemaNode<any> ? K : never;
	}[keyof TProperties];
	type RequiredKeys<TProperties extends Record<string, SchemaNode>> = Exclude<keyof TProperties, OptionalKeys<TProperties>>;
	type ObjectStatic<TProperties extends Record<string, SchemaNode>> = {
		[K in RequiredKeys<TProperties>]: Static<TProperties[K]>;
	} & {
		[K in OptionalKeys<TProperties>]?: Exclude<Static<TProperties[K]>, undefined>;
	};

	export interface TLocalizedValidationError {
		keyword: string;
		instancePath: string;
		params: unknown;
		message?: string;
	}

	interface TypeBuilder {
		String(options?: unknown): SchemaNode<string>;
		Number(options?: unknown): SchemaNode<number>;
		Integer(options?: unknown): SchemaNode<number>;
		Boolean(options?: unknown): SchemaNode<boolean>;
		Null(): SchemaNode<null>;
		Literal<TValue extends string | number | boolean | null>(value: TValue): SchemaNode<TValue>;
		Optional<TValue extends SchemaNode>(schema: TValue): OptionalSchemaNode<Static<TValue>>;
		Array<TValue extends SchemaNode>(schema: TValue, options?: unknown): SchemaNode<Array<Static<TValue>>>;
		Object<const TProperties extends Record<string, SchemaNode>>(
			properties: TProperties,
			options?: unknown,
		): SchemaNode<ObjectStatic<TProperties>>;
		Record<TKey extends SchemaNode, TValue extends SchemaNode>(
			key: TKey,
			value: TValue,
			options?: unknown,
		): SchemaNode<Record<string, Static<TValue>>>;
		Union<TValues extends readonly SchemaNode[]>(values: TValues, options?: unknown): SchemaNode<Static<TValues[number]>>;
	}

	export const Type: TypeBuilder;
	export function Compile<TValue extends SchemaNode>(schema: TValue): {
		Check(value: unknown): value is Static<TValue>;
		Errors(value: unknown): TLocalizedValidationError[];
	};
	export const Value: Record<string, unknown>;

	export type Api = string;
	export type KnownProvider = string;
	export type Transport = "sse" | "websocket" | "websocket-cached" | "auto" | string;
	export type OAuthProviderId = string;

	export interface Cost {
		input: number;
		output: number;
		cacheRead: number;
		cacheWrite: number;
		total?: number;
	}

	export interface Usage {
		input: number;
		output: number;
		cacheRead: number;
		cacheWrite: number;
		totalTokens?: number;
		cost?: Cost;
	}

	export interface TextContent {
		type: "text";
		text: string;
	}

	export interface ThinkingContent {
		type: "thinking";
		thinking: string;
	}

	export interface ImageContent {
		type: "image";
		mimeType?: string;
		data?: string;
		url?: string;
		path?: string;
	}

	export interface ToolCallContent {
		type: "toolCall";
		id: string;
		name: string;
		arguments: Record<string, unknown>;
		args?: Record<string, unknown>;
	}

	export interface ToolResultContent {
		type: "toolResult";
		toolCallId: string;
		toolName: string;
		result?: unknown;
		isError: boolean;
	}

	export type ContentBlock = TextContent | ThinkingContent | ImageContent | ToolCallContent | ToolResultContent;

	export interface UserMessage {
		role: "user";
		content: string | ContentBlock[];
		timestamp?: number;
		[key: string]: unknown;
	}

	export interface AssistantMessage {
		role: "assistant";
		content: ContentBlock[];
		timestamp: number;
		api?: Api;
		provider: string;
		model: string;
		usage: Usage;
		stopReason?: string;
		errorMessage?: string;
		[key: string]: unknown;
	}

	export interface ToolResultMessage {
		role: "toolResult";
		content: ContentBlock[];
		timestamp?: number;
		toolCallId: string;
		toolName: string;
		isError: boolean;
		[key: string]: unknown;
	}

	export type Message = UserMessage | AssistantMessage | ToolResultMessage;

	export interface Context {
		systemPrompt?: string;
		messages: Message[];
	}

	export interface SimpleStreamOptions {
		apiKey?: string;
		headers?: Record<string, string>;
		signal?: AbortSignal;
		sessionId?: string;
		maxTokens?: number;
		timeoutMs?: number;
		maxRetries?: number;
		maxRetryDelayMs?: number;
		reasoning?: string;
		transport?: Transport;
		[key: string]: unknown;
	}

	export interface TextDeltaEvent {
		type: "text_delta";
		delta: string;
	}

	export interface ThinkingDeltaEvent {
		type: "thinking_delta";
		delta: string;
	}

	export interface DoneEvent {
		type: "done";
		message: AssistantMessage;
	}

	export interface ErrorEvent {
		type: "error";
		error: { errorMessage?: string; [key: string]: unknown };
	}

	export type AssistantMessageEvent = TextDeltaEvent | ThinkingDeltaEvent | DoneEvent | ErrorEvent;

	export interface AssistantMessageEventStream extends AsyncIterable<AssistantMessageEvent> {
		result(): Promise<AssistantMessage>;
	}

	export interface OpenAICompletionsCompat {
		supportsStore?: boolean;
		supportsDeveloperRole?: boolean;
		supportsReasoningEffort?: boolean;
		supportsUsageInStreaming?: boolean;
		maxTokensField?: string;
		requiresToolResultName?: boolean;
		requiresAssistantAfterToolResult?: boolean;
		requiresThinkingAsText?: boolean;
		requiresReasoningContentOnAssistantMessages?: boolean;
		thinkingFormat?: string;
		cacheControlFormat?: string;
		openRouterRouting?: Record<string, unknown>;
		vercelGatewayRouting?: Record<string, unknown>;
		supportsStrictMode?: boolean;
		supportsLongCacheRetention?: boolean;
		[key: string]: unknown;
	}

	export interface OpenAIResponsesCompat {
		sendSessionIdHeader?: boolean;
		supportsLongCacheRetention?: boolean;
		[key: string]: unknown;
	}

	export interface AnthropicMessagesCompat {
		supportsEagerToolInputStreaming?: boolean;
		supportsLongCacheRetention?: boolean;
		sendSessionAffinityHeaders?: boolean;
		supportsCacheControlOnTools?: boolean;
		forceAdaptiveThinking?: boolean;
		[key: string]: unknown;
	}

	export interface Model<TApi extends Api = Api> {
		id: string;
		name: string;
		provider: string;
		api: TApi;
		baseUrl: string;
		reasoning?: boolean;
		thinkingLevelMap?: Record<string, string | null | undefined>;
		input: Array<"text" | "image">;
		cost: Cost;
		contextWindow: number;
		maxTokens: number;
		headers?: Record<string, string>;
		compat?: OpenAICompletionsCompat | OpenAIResponsesCompat | AnthropicMessagesCompat;
	}

	export interface OAuthCredentials {
		expires: number;
		[key: string]: unknown;
	}

	export interface OAuthDeviceCodeInfo {
		verificationUri: string;
		verificationUrl?: string;
		userCode: string;
		[key: string]: unknown;
	}

	export interface OAuthLoginCallbacks {
		onDeviceCode?(info: OAuthDeviceCodeInfo): void;
		[key: string]: unknown;
	}

	export interface OAuthProviderInfo {
		id: string;
		name: string;
		[key: string]: unknown;
	}

	export interface OAuthProviderInterface extends OAuthProviderInfo {
		login(callbacks?: OAuthLoginCallbacks): Promise<OAuthCredentials>;
		refreshToken(credentials: OAuthCredentials): Promise<OAuthCredentials>;
		getApiKey(credentials: OAuthCredentials): string;
	}

	export interface OAuthSelectOption {
		id: string;
		label: string;
		description?: string;
	}

	export interface OAuthSelectPrompt {
		options: OAuthSelectOption[];
		message: string;
		[key: string]: unknown;
	}

	export interface ApiProviderConfig {
		api: string;
		stream: (model: Model<Api>, context: Context, options?: SimpleStreamOptions) => AssistantMessageEventStream | Promise<AssistantMessageEventStream>;
		streamSimple?: (model: Model<Api>, context: Context, options?: SimpleStreamOptions) => AssistantMessageEventStream | Promise<AssistantMessageEventStream>;
	}

	export function getProviders(): string[];
	export function getModels(provider?: string): Model<Api>[];
	export function findEnvKeys(provider: string): string[] | undefined;
	export function getEnvApiKey(providerId: string): string | undefined;
	export function registerApiProvider(config: ApiProviderConfig, sourceId?: string): void;
	export function resetApiProviders(): void;
	export function streamSimple(model: Model<Api>, context: Context, options?: SimpleStreamOptions): AssistantMessageEventStream;
	export function completeSimple(model: Model<Api>, context: Context, options?: SimpleStreamOptions): Promise<AssistantMessage>;
	export function clampThinkingLevel<TLevel extends string | undefined>(model: Model<Api>, level?: TLevel): TLevel;
	export function getSupportedThinkingLevels(model: Model<Api>): string[];
	export function cleanupSessionResources(sessionId?: string): void;
	export function isContextOverflow(message: AssistantMessage, contextWindow?: number): boolean;
	export function modelsAreEqual(left: Model<Api> | undefined, right: Model<Api> | undefined): boolean;
}

declare module "@earendil-works/vimai-ai/oauth" {
	export interface OAuthCredentials {
		expires: number;
		[key: string]: unknown;
	}

	export interface OAuthDeviceCodeInfo {
		verificationUri: string;
		verificationUrl?: string;
		userCode: string;
		[key: string]: unknown;
	}

	export interface OAuthLoginCallbacks {
		onDeviceCode?(info: OAuthDeviceCodeInfo): void;
		[key: string]: unknown;
	}

	export interface OAuthProviderInterface {
		id: string;
		name: string;
		login(callbacks?: OAuthLoginCallbacks): Promise<OAuthCredentials>;
		refreshToken(credentials: OAuthCredentials): Promise<OAuthCredentials>;
		getApiKey(credentials: OAuthCredentials): string;
		[key: string]: unknown;
	}

	export interface OAuthSelectOption {
		id: string;
		label: string;
		description?: string;
	}

	export interface OAuthSelectPrompt {
		options: OAuthSelectOption[];
		message: string;
		[key: string]: unknown;
	}

	export function getOAuthProviders(): OAuthProviderInterface[];
	export function getOAuthProvider(providerId: string): OAuthProviderInterface | undefined;
	export function getOAuthApiKey(
		providerId: string,
		credentials: Record<string, OAuthCredentials>,
	): Promise<{ apiKey: string; newCredentials: OAuthCredentials } | null>;
	export function registerOAuthProvider(provider: OAuthProviderInterface): void;
	export function resetOAuthProviders(): void;
}

declare module "@earendil-works/vimai-agent-core" {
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
