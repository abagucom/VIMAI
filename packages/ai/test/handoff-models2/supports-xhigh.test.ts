import { describe, expect, it } from "vitest";
import { getModel, supportsThinkingLevel } from "../../src/models/models.ts";

describe("supportsThinkingLevel", () => {
	it("includes thinking levels for OpenAI models", () => {
		const model = getModel("openai", "gpt-5.4");
		expect(model).toBeDefined();
		expect(supportsThinkingLevel(model!, "xhigh")).toBeDefined();
	});
});
