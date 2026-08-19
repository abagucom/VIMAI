import { describe, expect, it } from "vitest";
import { getModel } from "../../src/models/models.ts";
import { complete, stream } from "../../src/utils-registry/stream.ts";
import type { Api, Context, Model, StreamOptions } from "../../src/types/types.ts";

type StreamOptionsWithExtras = StreamOptions & Record<string, unknown>;

const SURROGATE_PROMPT =
	"Repeat this string exactly back to me: 'Hello \uD83D\uDE00 World \uD83C\uDF89 JavaScript \uD83D\uDCA1'. Do not add any other text.";

async function testUnicodeSurrogatesStreaming<TApi extends Api>(llm: Model<TApi>, options: StreamOptionsWithExtras = {}) {
	const context: Context = {
		messages: [{ role: "user", content: SURROGATE_PROMPT, timestamp: Date.now() }],
	};

	const eventStream = stream(llm, context, options);

	for await (const _event of eventStream) {
		// Consume stream
	}

	const message = await eventStream.result();

	expect(message.stopReason).toBe("stop");
	expect(message.content.length).toBeGreaterThan(0);

	const textBlock = message.content.find((block) => block.type === "text");
	expect(textBlock).toBeDefined();
	if (textBlock && textBlock.type === "text") {
		expect(textBlock.text).toContain("\uD83D\uDE00");
	}
}

async function testUnicodeSurrogatesCompletion<TApi extends Api>(llm: Model<TApi>, options: StreamOptionsWithExtras = {}) {
	const context: Context = {
		messages: [{ role: "user", content: SURROGATE_PROMPT, timestamp: Date.now() }],
	};

	const message = await complete(llm, context, options);

	expect(message.stopReason).toBe("stop");
	expect(message.content.length).toBeGreaterThan(0);

	const textBlock = message.content.find((block) => block.type === "text");
	expect(textBlock).toBeDefined();
	if (textBlock && textBlock.type === "text") {
		expect(textBlock.text).toContain("\uD83D\uDE00");
	}
}

describe("Unicode Surrogate Pair Handling Tests", () => {
	describe.skipIf(!process.env.OPENAI_API_KEY)("OpenAI Completions Provider", () => {
		const { compat: _compat, ...baseModel } = getModel("openai", "gpt-4o-mini")!;
		void _compat;
		const llm: Model<"openai-completions"> = {
			...baseModel,
			api: "openai-completions",
		};

		it("should handle surrogate pairs in streaming", { retry: 3, timeout: 30000 }, async () => {
			await testUnicodeSurrogatesStreaming(llm);
		});

		it("should handle surrogate pairs in completion", { retry: 3, timeout: 30000 }, async () => {
			await testUnicodeSurrogatesCompletion(llm);
		});
	});

	describe.skipIf(!process.env.OPENAI_API_KEY)("OpenAI Responses Provider", () => {
		const llm = getModel("openai", "gpt-5.4-mini");

		it("should handle surrogate pairs in streaming", { retry: 3, timeout: 30000 }, async () => {
			await testUnicodeSurrogatesStreaming(llm);
		});

		it("should handle surrogate pairs in completion", { retry: 3, timeout: 30000 }, async () => {
			await testUnicodeSurrogatesCompletion(llm);
		});
	});
});
