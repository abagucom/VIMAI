import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import { dirname } from "node:path";
import type { AssistantMessage, Model } from "@earendil-works/vimai-ai";
import { theme } from "../interactive-theme-color/theme.js";
import { resolvePath } from "../utils/fs/paths.ts";
import {
	exportSessionToHtml,
	type ToolHtmlRenderer,
	type ContextUsage,
	type AgentMessage,
	type AgentState,
	type ExtensionRunner,
	type ReplacedSessionContext,
	calculateContextTokens,
	estimateContextTokens,
} from "../plugins-tool-view/index.js";
import { createToolHtmlRenderer } from "../modes/interactive-views/export/tool-renderer.js";
import type { SessionManager, SessionHeader } from "../session-storage-io/session-manager.js";
import { CURRENT_SESSION_VERSION, getLatestCompactionEntry } from "../session-storage-io/session-manager.js";
import type { SettingsManager } from "../system-settings/settings-manager.js";
import type { SessionStats } from "../session-branch-types/types.js";

export function getSessionStats(
	state: AgentState,
	sessionManager: SessionManager,
	contextUsage?: ContextUsage,
): SessionStats {
	const userMessages = state.messages.filter((m) => m.role === "user").length;
	const assistantMessages = state.messages.filter((m) => m.role === "assistant").length;
	const toolResults = state.messages.filter((m) => m.role === "toolResult").length;

	let toolCalls = 0;
	let totalInput = 0;
	let totalOutput = 0;
	let totalCacheRead = 0;
	let totalCacheWrite = 0;
	let totalCost = 0;

	for (const message of state.messages) {
		if (message.role === "assistant") {
			const assistantMsg = message as AssistantMessage;
			toolCalls += assistantMsg.content.filter((c) => c.type === "toolCall").length;
			totalInput += assistantMsg.usage.input;
			totalOutput += assistantMsg.usage.output;
			totalCacheRead += assistantMsg.usage.cacheRead;
			totalCacheWrite += assistantMsg.usage.cacheWrite;
			totalCost += assistantMsg.usage.cost?.total ?? 0;
		}
	}

	return {
		sessionFile: sessionManager.getSessionFile(),
		sessionId: sessionManager.getSessionId(),
		userMessages,
		assistantMessages,
		toolCalls,
		toolResults,
		totalMessages: state.messages.length,
		tokens: {
			input: totalInput,
			output: totalOutput,
			cacheRead: totalCacheRead,
			cacheWrite: totalCacheWrite,
			total: totalInput + totalOutput + totalCacheRead + totalCacheWrite,
		},
		cost: totalCost,
		contextUsage,
	};
}

export function getContextUsage(
	model: Model<any> | undefined,
	messages: AgentMessage[],
	sessionManager: SessionManager,
): ContextUsage | undefined {
	if (!model) return undefined;

	const contextWindow = model.contextWindow ?? 0;
	if (contextWindow <= 0) return undefined;

	const branchEntries = sessionManager.getBranch();
	const latestCompaction = getLatestCompactionEntry(branchEntries);

	if (latestCompaction) {
		const compactionIndex = branchEntries.lastIndexOf(latestCompaction);
		let hasPostCompactionUsage = false;
		for (let i = branchEntries.length - 1; i > compactionIndex; i--) {
			const entry = branchEntries[i];
			if (entry.type === "message" && entry.message.role === "assistant") {
				const assistant = entry.message;
				if (assistant.stopReason !== "aborted" && assistant.stopReason !== "error") {
					const contextTokens = ((calculateContextTokens as any) || (() => 0))(assistant.usage as any);
					if (contextTokens > 0) {
						hasPostCompactionUsage = true;
					}
					break;
				}
			}
		}

		if (!hasPostCompactionUsage) {
			return { tokens: null, contextWindow, percent: null };
		}
	}

	const estimate = ((estimateContextTokens as any) || (() => ({ tokens: 0 })))(messages);
	const percent = (estimate.tokens / contextWindow) * 100;

	return {
		tokens: estimate.tokens,
		contextWindow,
		percent,
	};
}

export async function exportToHtml(
	sessionManager: SessionManager,
	state: AgentState,
	settingsManager: SettingsManager,
	getToolDefinition: (name: string) => any,
	outputPath?: string,
): Promise<string> {
	const themeName = settingsManager.getTheme();
	const toolRenderer: ToolHtmlRenderer = ((createToolHtmlRenderer as any) || (() => ({})))({
		getToolDefinition,
		theme,
		cwd: sessionManager.getCwd(),
	});

	return await ((exportSessionToHtml as any) || (async () => ""))(sessionManager, state, {
		outputPath,
		themeName,
		toolRenderer,
	});
}

export function exportToJsonl(
	sessionManager: SessionManager,
	outputPath?: string,
): string {
	const filePath = resolvePath(
		outputPath ?? `session-${new Date().toISOString().replace(/[:.]/g, "-")}.jsonl`,
		process.cwd(),
	);
	const dir = dirname(filePath);
	if (!existsSync(dir)) {
		mkdirSync(dir, { recursive: true });
	}

	const header: SessionHeader = {
		type: "session",
		version: CURRENT_SESSION_VERSION,
		id: sessionManager.getSessionId(),
		timestamp: new Date().toISOString(),
		cwd: sessionManager.getCwd(),
	};

	const branchEntries = sessionManager.getBranch();
	const lines = [JSON.stringify(header)];

	let prevId: string | null = null;
	for (const entry of branchEntries) {
		const linear = { ...entry, parentId: prevId };
		lines.push(JSON.stringify(linear));
		prevId = entry.id;
	}

	writeFileSync(filePath, `${lines.join("\n")}\n`);
	return filePath;
}

export function getLastAssistantText(messages: AgentMessage[]): string | undefined {
	const lastAssistant = messages
		.slice()
		.reverse()
		.find((m) => {
			if (m.role !== "assistant") return false;
			const msg = m as AssistantMessage;
			if (msg.stopReason === "aborted" && msg.content.length === 0) return false;
			return true;
		});

	if (!lastAssistant) return undefined;

	let text = "";
	for (const content of (lastAssistant as AssistantMessage).content) {
		if (content.type === "text") {
			text += content.text;
		}
	}

	return text.trim() || undefined;
}

export function createReplacedSessionContext(
	runner: ExtensionRunner,
	sendCustomMessage: (msg: any, opts: any) => Promise<void>,
	sendUserMessage: (content: any, opts: any) => Promise<void>,
): ReplacedSessionContext {
	const context = Object.defineProperties(
		{},
		Object.getOwnPropertyDescriptors(runner.createCommandContext()),
	) as ReplacedSessionContext;
	context.sendMessage = (message, options) => sendCustomMessage(message, options);
	context.sendUserMessage = (content, options) => sendUserMessage(content, options);
	return context;
}

