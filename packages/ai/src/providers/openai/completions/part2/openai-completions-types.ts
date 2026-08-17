import type OpenAI from "openai";
import type {
	CacheRetention,
	Message,
	ModelThinkingLevel,
	OpenAICompletionsCompat,
	StreamOptions,
	TextContent,
	ThinkingContent,
	ToolCall,
} from "../../../../types.ts";

export function hasToolHistory(messages: Message[]): boolean {
	return messages.some(
		(m) =>
			(m.role === "assistant" && m.content.some((c) => c.type === "toolCall")) ||
			m.role === "toolResult",
	);
}

export function isTextContentBlock(block: { type: string }): block is TextContent {
	return block.type === "text";
}

export function isThinkingContentBlock(block: { type: string }): block is ThinkingContent {
	return block.type === "thinking";
}

export function isToolCallBlock(block: { type: string }): block is ToolCall {
	return block.type === "toolCall";
}

export interface OpenAICompletionsOptions extends StreamOptions {
	compat?: OpenAICompletionsCompat;
	reasoningEffort?: ModelThinkingLevel;
	toolChoice?: unknown;
}

export interface OpenAICompatCacheControl {
	type: "ephemeral";
}

export type ResolvedOpenAICompletionsCompat = Omit<Required<OpenAICompletionsCompat>, "extraBody"> & {
	extraBody?: Record<string, unknown>;
};

export type ChatCompletionInstructionMessageParam =
	| OpenAI.Chat.Completions.ChatCompletionDeveloperMessageParam
	| OpenAI.Chat.Completions.ChatCompletionSystemMessageParam;

export type ChatCompletionTextPartWithCacheControl = OpenAI.Chat.Completions.ChatCompletionContentPartText & {
	cache_control?: OpenAICompatCacheControl;
};

export type ChatCompletionToolWithCacheControl = OpenAI.Chat.Completions.ChatCompletionTool & {
	cache_control?: OpenAICompatCacheControl;
};

export function resolveCacheRetention(cacheRetention?: CacheRetention): CacheRetention {
	if (cacheRetention) {
		return cacheRetention;
	}
	if (typeof process !== "undefined" && process.env.PI_CACHE_RETENTION) {
		return process.env.PI_CACHE_RETENTION as CacheRetention;
	}
	return "short";
}
