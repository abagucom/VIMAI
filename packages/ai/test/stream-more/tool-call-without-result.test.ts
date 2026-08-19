import { describe, expect, it } from "vitest";
import { getModel } from "../../src/models/models.ts";
import { complete } from "../../src/utils-registry/stream.ts";
import type { Api, AssistantMessage, Context, Model, StreamOptions, Tool } from "../../src/types/types.ts";

type StreamOptionsWithExtras = StreamOptions & Record<string, unknown>;

const weatherTool: Tool = {
	name: "get_weather",
	description: "Get the current weather for a given city.",
	parameters: {
		type: "object",
		properties: {
			city: { type: "string", description: "The city name" },
		},
		required: ["city"],
	},
};

async function testToolCallWithoutResult<TApi extends Api>(llm: Model<TApi>, options: StreamOptionsWithExtras = {}) {
	const assistantMessageWithToolCall: AssistantMessage = {
		role: "assistant",
		content: [
			{
				type: "toolCall",
				id: "call_weather_1",
				name: "get_weather",
				arguments: { city: "Tokyo" },
			},
		],
		api: llm.api,
		provider: llm.provider,
		model: llm.id,
		usage: {
			input: 10,
			output: 10,
			cacheRead: 0,
			cacheWrite: 0,
			totalTokens: 20,
			cost: { input: 0, output: 0, cacheRead: 0, cacheWrite: 0, total: 0 },
		},
		stopReason: "toolUse",
		timestamp: Date.now(),
	};

	const context: Context = {
		messages: [
			{ role: "user", content: "Check the weather in Tokyo", timestamp: Date.now() },
			assistantMessageWithToolCall,
			{ role: "user", content: "Nevermind, just tell me a joke instead.", timestamp: Date.now() },
		],
		tools: [weatherTool],
	};

	const response = await complete(llm, context, options);

	expect(response.stopReason).toBe("stop");
	expect(response.content.length).toBeGreaterThan(0);
}

describe("Tool Call Without Result Tests", () => {
	describe.skipIf(!process.env.OPENAI_API_KEY)("OpenAI Completions Provider", () => {
		const { compat: _compat, ...baseModel } = getModel("openai", "gpt-4o-mini")!;
		void _compat;
		const llm: Model<"openai-completions"> = {
			...baseModel,
			api: "openai-completions",
		};

		it("should handle follow-up user message without prior tool result", { retry: 3, timeout: 30000 }, async () => {
			await testToolCallWithoutResult(llm);
		});
	});

	describe.skipIf(!process.env.OPENAI_API_KEY)("OpenAI Responses Provider", () => {
		const llm = getModel("openai", "gpt-5.4-mini");

		it("should handle follow-up user message without prior tool result", { retry: 3, timeout: 30000 }, async () => {
			await testToolCallWithoutResult(llm);
		});
	});
});
