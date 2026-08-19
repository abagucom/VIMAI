import { describe, expect, it } from "vitest";
import { getModel } from "../../src/models/models.ts";
import { stream } from "../../src/utils-registry/stream.ts";
import type { Context } from "../../src/types/types.ts";

function makeContext(): Context {
	return {
		messages: [
			{
				role: "user",
				content: `What is ${(Math.random() * 100) | 0} + ${(Math.random() * 100) | 0}? Think step by step.`,
				timestamp: Date.now(),
			},
		],
	};
}

describe.skipIf(!process.env.OPENAI_API_KEY)("xhigh reasoning", () => {
	describe("gpt-4o", () => {
		it("should work with openai-responses", async () => {
			const model = getModel("openai", "gpt-4o");
			if (!model) return;
			const s = stream(model, makeContext());
			let hasText = false;

			for await (const event of s) {
				if (event.type === "text_start" || event.type === "text_delta") {
					hasText = true;
				}
			}

			const response = await s.result();
			expect(response.stopReason, `Error: ${response.errorMessage}`).toBe("stop");
			expect(hasText || response.content.some((b) => b.type === "text")).toBe(true);
		});
	});
});
