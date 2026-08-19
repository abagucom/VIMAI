import { describe, expect, it } from "vitest";
import { getModel } from "../../src/models/models.ts";
import { stream } from "../../src/utils-registry/stream.ts";
import type { Api, Context, Model, StreamOptions } from "../../src/types/types.ts";

type StreamOptionsWithExtras = StreamOptions & Record<string, unknown>;

async function testTotalTokensField<TApi extends Api>(llm: Model<TApi>, options: StreamOptionsWithExtras = {}) {
	const context: Context = {
		messages: [
			{
				role: "user",
				content: "Say hello and count to 3.",
				timestamp: Date.now(),
			},
		],
	};

	const eventStream = stream(llm, context, options);

	for await (const _event of eventStream) {
		// Consume stream
	}

	const message = await eventStream.result();

	expect(message.usage).toBeDefined();
	expect(typeof message.usage.input).toBe("number");
	expect(typeof message.usage.output).toBe("number");
	expect(typeof message.usage.totalTokens).toBe("number");

	expect(message.usage.totalTokens).toBe(message.usage.input + message.usage.output);
}

describe("Total Tokens Integration Tests", () => {
	describe.skipIf(!process.env.OPENAI_API_KEY)("OpenAI Completions Provider", () => {
		const { compat: _compat, ...baseModel } = getModel("openai", "gpt-4o-mini")!;
		void _compat;
		const llm: Model<"openai-completions"> = {
			...baseModel,
			api: "openai-completions",
		};

		it("should populate totalTokens accurately", { retry: 3, timeout: 30000 }, async () => {
			await testTotalTokensField(llm);
		});
	});

	describe.skipIf(!process.env.OPENAI_API_KEY)("OpenAI Responses Provider", () => {
		const llm = getModel("openai", "gpt-5.4-mini");

		it("should populate totalTokens accurately", { retry: 3, timeout: 30000 }, async () => {
			await testTotalTokensField(llm, { reasoningEffort: "low" });
		});
	});
});
