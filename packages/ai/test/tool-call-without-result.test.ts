import { Type } from "typebox";
import { describe, expect, it } from "vitest";
import { getModel } from "../src/models.ts";
import { complete } from "../src/stream.ts";
import type { Api, Context, Model, StreamOptions, Tool } from "../src/types.ts";

type StreamOptionsWithExtras = StreamOptions & Record<string, unknown>;

const calculateSchema = Type.Object({
	expression: Type.String({ description: "The mathematical expression to evaluate" }),
});

const calculateTool: Tool = {
	name: "calculate",
	description: "Evaluate mathematical expressions",
	parameters: calculateSchema,
};

async function testToolCallWithoutResult<TApi extends Api>(model: Model<TApi>, options: StreamOptionsWithExtras = {}) {
	const context: Context = {
		systemPrompt: "You are a helpful assistant. Use the calculate tool when asked to perform calculations.",
		messages: [],
		tools: [calculateTool],
	};

	const userMessage = {
		role: "user" as const,
		content: "Calculate 15 * 4",
		timestamp: Date.now(),
	};
	context.messages.push(userMessage);

	const assistantResponse = await complete(model, context, options);

	expect(assistantResponse).toBeDefined();
	expect(assistantResponse.role).toBe("assistant");
	expect(assistantResponse.content).toBeDefined();

	const hasToolCall = assistantResponse.content.some((block) => block.type === "toolCall");

	if (hasToolCall) {
		context.messages.push(assistantResponse);

		const followUpUserMessage = {
			role: "user" as const,
			content: "What is 10 + 5?",
			timestamp: Date.now(),
		};
		context.messages.push(followUpUserMessage);

		const followUpResponse = await complete(model, context, options);

		expect(followUpResponse).toBeDefined();
		expect(followUpResponse.role).toBe("assistant");
		expect(followUpResponse.content).toBeDefined();
	}
}

describe("Tool Call Without Result Tests", () => {
	describe.skipIf(!process.env.OPENAI_API_KEY)("OpenAI Completions Provider", () => {
		const { compat: _compat, ...baseModel } = getModel("openai", "gpt-4o-mini")!;
		void _compat;
		const llm: Model<"openai-completions"> = {
			...baseModel,
			api: "openai-completions",
		};

		it("should handle conversation flow when tool call is followed by user message without result", { retry: 3, timeout: 30000 }, async () => {
			await testToolCallWithoutResult(llm);
		});
	});

	describe.skipIf(!process.env.OPENAI_API_KEY)("OpenAI Responses Provider", () => {
		const llm = getModel("openai", "gpt-5.4-mini");

		it("should handle conversation flow when tool call is followed by user message without result", { retry: 3, timeout: 30000 }, async () => {
			await testToolCallWithoutResult(llm, { reasoningEffort: "low" });
		});
	});
});
