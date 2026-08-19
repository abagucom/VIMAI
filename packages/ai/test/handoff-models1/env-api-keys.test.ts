import { afterEach, describe, expect, it } from "vitest";
import { findEnvKeys, getEnvApiKey } from "../../src/utils-registry/env-api-keys.ts";

const originalOpenAiKey = process.env.OPENAI_API_KEY;

afterEach(() => {
	if (originalOpenAiKey === undefined) {
		delete process.env.OPENAI_API_KEY;
	} else {
		process.env.OPENAI_API_KEY = originalOpenAiKey;
	}
});

describe("environment API keys", () => {
	it("resolves OpenAI credentials from OPENAI_API_KEY", () => {
		process.env.OPENAI_API_KEY = "test-openai-key";
		expect(findEnvKeys("openai")).toEqual(["OPENAI_API_KEY"]);
		expect(getEnvApiKey("openai")).toBe("test-openai-key");
	});
});
