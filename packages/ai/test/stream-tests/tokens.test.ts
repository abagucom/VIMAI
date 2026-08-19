import { describe, expect, it } from "vitest";
import { getModel } from "../../src/models/models.ts";
import { stream } from "../../src/utils-registry/stream.ts";
import type { Api, Context, Model, StreamOptions } from "../../src/types/types.ts";

type StreamOptionsWithExtras = StreamOptions & Record<string, unknown>;

async function testTokensOnAbort<TApi extends Api>(llm: Model<TApi>, options: StreamOptionsWithExtras = {}) {
	const context: Context = {
		messages: [
			{
				role: "user",
				content: "Write a very long essay about the history of mathematics, starting from ancient Mesopotamia to modern string theory.",
				timestamp: Date.now(),
			},
		],
	};

	const eventStream = stream(llm, context, options);

	let chunkCount = 0;

	for await (const _event of eventStream) {
		chunkCount++;
		if (chunkCount >= 3) {
			break;
		}
	}

	const message = await eventStream.result();
	expect(message).toBeDefined();
	expect(message.usage).toBeDefined();
}

describe("Token Statistics on Abort", () => {
	describe.skipIf(!process.env.OPENAI_API_KEY)("OpenAI Completions Provider", () => {
		const { compat: _compat, ...baseModel } = getModel("openai", "gpt-4o-mini");
		void _compat;
		const llm: Model<"openai-completions"> = {
			...baseModel,
			api: "openai-completions",
		};

		it("should include token stats when aborted mid-stream", { retry: 3, timeout: 30000 }, async () => {
			await testTokensOnAbort(llm);
		});
	});

	describe.skipIf(!process.env.OPENAI_API_KEY)("OpenAI Responses Provider", () => {
		const llm = getModel("openai", "gpt-4o");
		if (!llm) return;

		it("should include token stats when aborted mid-stream", { retry: 3, timeout: 30000 }, async () => {
			await testTokensOnAbort(llm);
		});
	});
});
