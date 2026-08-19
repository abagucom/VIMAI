import { describe, expect, it } from "vitest";
import { getModel } from "../../src/models/models.ts";
import { complete } from "../../src/utils-registry/stream.ts";
import type { Api, AssistantMessage, Context, Model, StreamOptions, UserMessage } from "../../src/types/types.ts";

type StreamOptionsWithExtras = StreamOptions & Record<string, unknown>;

async function testEmptyMessage<TApi extends Api>(llm: Model<TApi>, options: StreamOptionsWithExtras = {}) {
	const emptyMessage: UserMessage = {
		role: "user",
		content: [],
		timestamp: Date.now(),
	};

	const context: Context = {
		messages: [emptyMessage],
	};

	const result = await complete(llm, context, options);

	expect(result).toBeDefined();
	expect(result.role).toBe("assistant");
	expect(result.content).toBeDefined();
	expect(Array.isArray(result.content)).toBe(true);
}

async function testEmptyStringMessage<TApi extends Api>(llm: Model<TApi>, options: StreamOptionsWithExtras = {}) {
	const emptyMessage: UserMessage = {
		role: "user",
		content: "",
		timestamp: Date.now(),
	};

	const context: Context = {
		messages: [emptyMessage],
	};

	const result = await complete(llm, context, options);

	expect(result).toBeDefined();
	expect(result.role).toBe("assistant");
	expect(result.content).toBeDefined();
	expect(Array.isArray(result.content)).toBe(true);
}

async function testWhitespaceOnlyMessage<TApi extends Api>(llm: Model<TApi>, options: StreamOptionsWithExtras = {}) {
	const whitespaceMessage: UserMessage = {
		role: "user",
		content: "   \n\t  ",
		timestamp: Date.now(),
	};

	const context: Context = {
		messages: [whitespaceMessage],
	};

	const result = await complete(llm, context, options);

	expect(result).toBeDefined();
	expect(result.role).toBe("assistant");
	expect(result.content).toBeDefined();
	expect(Array.isArray(result.content)).toBe(true);
}

async function testEmptyAssistantMessage<TApi extends Api>(llm: Model<TApi>, options: StreamOptionsWithExtras = {}) {
	const messages: (UserMessage | AssistantMessage)[] = [
		{
			role: "user",
			content: "Hello",
			timestamp: Date.now() - 2000,
		},
		{
			role: "assistant",
			content: [],
			api: llm.api,
			provider: llm.provider,
			model: llm.id,
			usage: { input: 0, output: 0, cacheRead: 0, cacheWrite: 0, totalTokens: 0, cost: { input: 0, output: 0, cacheRead: 0, cacheWrite: 0, total: 0 } },
			stopReason: "stop",
			timestamp: Date.now() - 1000,
		},
		{
			role: "user",
			content: "Are you still there?",
			timestamp: Date.now(),
		},
	];

	const context: Context = { messages };
	const result = await complete(llm, context, options);

	expect(result).toBeDefined();
	expect(result.role).toBe("assistant");
	expect(result.content).toBeDefined();
	expect(Array.isArray(result.content)).toBe(true);
}

describe("AI Providers Empty Message Tests", () => {
	describe.skipIf(!process.env.OPENAI_API_KEY)("OpenAI Completions Provider Empty Messages", () => {
		const llm = getModel("openai", "gpt-4o-mini");

		it("should handle empty content array", { retry: 3, timeout: 30000 }, async () => {
			await testEmptyMessage(llm);
		});

		it("should handle empty string content", { retry: 3, timeout: 30000 }, async () => {
			await testEmptyStringMessage(llm);
		});

		it("should handle whitespace-only content", { retry: 3, timeout: 30000 }, async () => {
			await testWhitespaceOnlyMessage(llm);
		});

		it("should handle empty assistant message in conversation", { retry: 3, timeout: 30000 }, async () => {
			await testEmptyAssistantMessage(llm);
		});
	});
});
