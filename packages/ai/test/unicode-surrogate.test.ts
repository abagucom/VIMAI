import { describe, expect, it } from "vitest";
import { getModel } from "../src/models.ts";
import { complete } from "../src/stream.ts";
import type { Api, Context, Model, StreamOptions } from "../src/types.ts";

type StreamOptionsWithExtras = StreamOptions & Record<string, unknown>;

const SURROGATE_PAIR_TEST_STRING = "Test string with emoji 😀 and special characters 𐍈 €";

async function testUnicodeSurrogateHandling<TApi extends Api>(model: Model<TApi>, options: StreamOptionsWithExtras = {}) {
	const context: Context = {
		messages: [
			{
				role: "user",
				content: `Repeat this string exactly: "${SURROGATE_PAIR_TEST_STRING}"`,
				timestamp: Date.now(),
			},
		],
	};

	const result = await complete(model, context, options);

	expect(result).toBeDefined();
	expect(result.role).toBe("assistant");
	expect(result.content).toBeDefined();
	expect(Array.isArray(result.content)).toBe(true);
}

describe("Unicode Surrogate Pair Handling Tests", () => {
	describe.skipIf(!process.env.OPENAI_API_KEY)("OpenAI Completions Provider", () => {
		const { compat: _compat, ...baseModel } = getModel("openai", "gpt-4o-mini")!;
		void _compat;
		const llm: Model<"openai-completions"> = {
			...baseModel,
			api: "openai-completions",
		};

		it("should handle surrogate pairs without error", { retry: 3, timeout: 30000 }, async () => {
			await testUnicodeSurrogateHandling(llm);
		});
	});

	describe.skipIf(!process.env.OPENAI_API_KEY)("OpenAI Responses Provider", () => {
		const llm = getModel("openai", "gpt-5.4-mini");

		it("should handle surrogate pairs without error", { retry: 3, timeout: 30000 }, async () => {
			await testUnicodeSurrogateHandling(llm, { reasoningEffort: "low" });
		});
	});
});
