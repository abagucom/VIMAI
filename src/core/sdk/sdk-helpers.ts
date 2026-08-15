import type { AgentMessage } from "@earendil-works/vimai-agent-core";
import type { Message, Model } from "@earendil-works/vimai-ai";
import { getAgentDir } from "../../config.js";
import { convertToLlm } from "../messages.js";
import type { SettingsManager } from "../settings-manager/settings-manager.js";
import { isInstallTelemetryEnabled } from "../telemetry.js";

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

export function convertToLlmWithBlockImages(messages: AgentMessage[], settingsManager: SettingsManager): Message[] {
	const converted = convertToLlm(messages);
	if (!settingsManager.getBlockImages()) {
		return converted;
	}
	return converted.map((msg) => {
		if (msg.role === "user" || msg.role === "toolResult") {
			const content = msg.content;
			if (Array.isArray(content)) {
				const hasImages = content.some((c) => c.type === "image");
				if (hasImages) {
					const filteredContent = content
						.map((c) => (c.type === "image" ? { type: "text" as const, text: "Image reading is disabled." } : c))
						.filter(
							(c, i, arr) =>
								!(
									c.type === "text" &&
									c.text === "Image reading is disabled." &&
									i > 0 &&
									arr[i - 1].type === "text" &&
									(arr[i - 1] as { type: "text"; text: string }).text === "Image reading is disabled."
								),
						);
					return { ...msg, content: filteredContent };
				}
			}
		}
		return msg;
	});
}
