import { describe, expect, it } from "vitest";
import { getModel } from "../src/models.ts";
import { complete } from "../src/stream.ts";
import type { Api, Context, Model, StreamOptions } from "../src/types.ts";

type StreamOptionsWithExtras = StreamOptions & Record<string, unknown>;

async function testTotalTokensPopulated<TApi extends Api>(model: Model<TApi>, options: StreamOptionsWithExtras = {}) {
	const context: Context = {
		messages: [
			{
				role: "user",
				content: "Say 'hello world' in JSON format",
				timestamp: Date.now(),
			},
		],
	};

	const result = await complete(model, context, options);

	expect(result).toBeDefined();
	expect(result.role).toBe("assistant");
	expect(result.usage).toBeDefined();
	expect(result.usage.input).toBeGreaterThan(0);
	expect(result.usage.output).toBeGreaterThan(0);
	expect(result.usage.totalTokens).toBeGreaterThan(0);
	expect(result.usage.totalTokens).toBe(result.usage.input + result.usage.output);
}

describe("Total Tokens Integration Tests", () => {
	describe.skipIf(!process.env.OPENAI_API_KEY)("OpenAI Completions Provider", () => {
		const { compat: _compat, ...baseModel } = getModel("openai", "gpt-4o-mini")!;
		void _compat;
		const llm: Model<"openai-completions"> = {
			...baseModel,
			api: "openai-completions",
		};

		it("should populate usage.totalTokens correctly", { retry: 3, timeout: 30000 }, async () => {
			await testTotalTokensPopulated(llm);
		});
	});

	describe.skipIf(!process.env.OPENAI_API_KEY)("OpenAI Responses Provider", () => {
		const llm = getModel("openai", "gpt-5.4-mini");

		it("should populate usage.totalTokens correctly", { retry: 3, timeout: 30000 }, async () => {
			await testTotalTokensPopulated(llm, { reasoningEffort: "low" });
		});
	});
});
