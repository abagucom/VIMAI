import type { AgentMessage } from "../plugins-tool-view/index.js";
import type { Message, Model } from "@earendil-works/vimai-ai";
import { getAgentDir } from "../app/app-entry/config.js";
import { convertToLlm } from "../../packages/agent/src/harness-output-text/messages.js";
import type { SettingsManager } from "../system-settings/settings-manager.js";
import { isInstallTelemetryEnabled } from "../system-shortcuts/telemetry.js";

export function getDefaultAgentDir(): string {
	return getAgentDir();
}

export function getAttributionHeaders(
	model: Model<any>,
	settingsManager: SettingsManager,
	sessionId?: string,
): Record<string, string> | undefined {
	if (
		sessionId &&
		(model.provider === "opencode" || model.provider === "opencode-go" || model.baseUrl.includes("opencode.ai"))
	) {
		return { "x-opencode-session": sessionId, "x-opencode-client": "vimai" };
	}

	if (!isInstallTelemetryEnabled(settingsManager)) {
		return undefined;
	}

	if (model.provider === "openrouter" || model.baseUrl.includes("openrouter.ai")) {
		return {
			"HTTP-Referer": "https://vimai.dev",
			"X-OpenRouter-Title": "vimai",
			"X-OpenRouter-Categories": "cli-agent",
		};
	}

	if (
		model.provider === "cloudflare-workers-ai" ||
		model.provider === "cloudflare-ai-gateway" ||
		model.baseUrl.includes("api.cloudflare.com") ||
		model.baseUrl.includes("gateway.ai.cloudflare.com")
	) {
		return {
			"User-Agent": "vimai-coding-agent",
		};
	}

	return undefined;
}

export function convertToLlmWithBlockImages(messages: AgentMessage[], _settingsManager: SettingsManager): Message[] {
	return convertToLlm(messages);
}
