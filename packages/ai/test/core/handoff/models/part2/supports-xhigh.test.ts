import { describe, expect, it } from "vitest";
import { getModel, getSupportedThinkingLevels } from "../../../../../src/models.ts";

describe("getSupportedThinkingLevels", () => {
	it("includes thinking levels for OpenAI models", () => {
		const model = getModel("openai", "gpt-5.4");
		expect(model).toBeDefined();
		expect(getSupportedThinkingLevels(model!)).toBeDefined();
	});
});
