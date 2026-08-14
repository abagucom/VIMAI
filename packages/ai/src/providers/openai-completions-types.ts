import type OpenAI from "openai";
import type {
	CacheRetention,
	ImageContent,
	Message,
	OpenAICompletionsCompat,
	StreamOptions,
	TextContent,
	ThinkingContent,
	ToolCall,
} from "../types.js";

export function hasToolHistory(messages: Message[]): boolean {
	return messages.some(
		(m) =>
			(m.role === "assistant" && m.content.some((c) => c.type === "tool_call")) ||
			m.role === "tool_result",
	);
}

export function isTextContentBlock(block: { type: string }): block is TextContent {
	return block.type === "text";
}

export function isThinkingContentBlock(block: { type: string }): block is ThinkingContent {
	return block.type === "thinking";
}

export function isToolCallBlock(block: { type: string }): block is ToolCall {
	return block.type === "tool_call";
}

export function isImageContentBlock(block: { type: string }): block is ImageContent {
	return block.type === "image";
}

export interface OpenAICompletionsOptions extends StreamOptions {
	compat?: OpenAICompletionsCompat;
	reasoningEffort?: "low" | "medium" | "high";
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
	return cacheRetention ?? "none";
}
