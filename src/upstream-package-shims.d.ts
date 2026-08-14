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
		compat?: OpenAICompletionsCompat | OpenAIResponsesCompat;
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




