import type { Usage } from "@earendil-works/vimai-ai";
import type { AgentMessage, SessionTreeEntry } from "../agent-core/types.js";

export function calculateContextTokens(usage: Usage): number {
	return (usage.input ?? (usage as any).inputTokens ?? 0) + (usage.output ?? (usage as any).outputTokens ?? 0) + (usage.cacheRead ?? (usage as any).cacheReadInputTokens ?? 0) + (usage.cacheWrite ?? (usage as any).cacheCreationInputTokens ?? 0);
}

function getAssistantUsage(msg: AgentMessage): Usage | undefined {
	if (msg.role === "assistant" && msg.usage && (msg.usage.input || (msg.usage as any).inputTokens)) {
		const stopReason = (msg as any).stopReason;
		if (stopReason === "aborted" || stopReason === "error") return undefined;
		return msg.usage;
	}
	return undefined;
}

export function getLastAssistantUsage(entries: SessionTreeEntry[]): Usage | undefined {
	for (let i = entries.length - 1; i >= 0; i--) {
		const entry = entries[i];
		if (entry.type === "message") {
			const usage = getAssistantUsage(entry.message as AgentMessage);
			if (usage) return usage;
		}
	}
	return undefined;
}

export interface ContextUsageEstimate {
	tokens: number;
	fromUsage: boolean;
	usageTokenCount?: number;
	usageTokens?: number;
	estimatedTrailingTokens?: number;
	lastUsageIndex: number | null;
}

function getLastAssistantUsageInfo(messages: AgentMessage[]): { usage: Usage; index: number } | undefined {
	for (let i = messages.length - 1; i >= 0; i--) {
		const usage = getAssistantUsage(messages[i]);
		if (usage) return { usage, index: i };
	}
	return undefined;
}

export function estimateContextTokens(messages: AgentMessage[]): ContextUsageEstimate {
	const lastUsageInfo = getLastAssistantUsageInfo(messages);
	if (!lastUsageInfo) {
		let total = 0;
		for (const msg of messages) total += estimateTokens(msg);
		return { tokens: total, fromUsage: false, lastUsageIndex: null };
	}

	const usageTokenCount = calculateContextTokens(lastUsageInfo.usage);
	let trailingTokens = 0;
	for (let i = lastUsageInfo.index + 1; i < messages.length; i++) {
		trailingTokens += estimateTokens(messages[i]);
	}

	return {
		tokens: usageTokenCount + trailingTokens,
		fromUsage: true,
		usageTokenCount,
		usageTokens: usageTokenCount,
		estimatedTrailingTokens: trailingTokens,
		lastUsageIndex: lastUsageInfo.index,
	};
}

export function shouldCompact(contextTokens: number, contextWindow: number, settings: { enabled?: boolean; reserveTokens: number }): boolean {
	if (settings.enabled === false) return false;
	if (contextWindow <= 0) return false;
	const threshold = contextWindow - settings.reserveTokens;
	return contextTokens >= threshold;
}

export function estimateTokens(message: AgentMessage): number {
	let chars = 0;
	switch (message.role) {
		case "user": {
			if (typeof message.content === "string") chars = message.content.length;
			else {
				for (const block of message.content) {
					if (block.type === "text") chars += block.text.length;
				}
			}
			return Math.ceil(chars / 4);
		}
		case "assistant": {
			for (const block of message.content) {
				if (block.type === "text") chars += block.text.length;
				if (block.type === "thinking") chars += block.thinking.length;
				if (block.type === "toolCall") chars += block.name.length + safeJsonStringify(block.arguments).length;
			}
			return Math.ceil(chars / 4);
		}
		case "custom":
		case "toolResult": {
			if (typeof message.content === "string") chars = message.content.length;
			else {
				for (const block of message.content) {
					if (block.type === "text" && block.text) chars += block.text.length;
				}
			}
			return Math.ceil(chars / 4);
		}
		case "bashExecution": {
			chars = message.command.length + message.output.length;
			return Math.ceil(chars / 4);
		}
		case "branchSummary":
		case "compactionSummary": {
			chars = message.summary.length;
			return Math.ceil(chars / 4);
		}
	}
	return 0;
}

function safeJsonStringify(value: unknown): string {
	try {
		return JSON.stringify(value) ?? "undefined";
	} catch {
		return "[unserializable]";
	}
}

function findValidCutPoints(entries: SessionTreeEntry[], startIndex: number, endIndex: number): number[] {
	const cutPoints: number[] = [];
	for (let i = startIndex; i < endIndex; i++) {
		const entry = entries[i];
		if (entry.type === "message") {
			const role = entry.message.role;
			if (role !== "toolResult") cutPoints.push(i);
		}
		if (entry.type === "branch_summary" || entry.type === "custom_message") {
			cutPoints.push(i);
		}
	}
	return cutPoints;
}

export function findTurnStartIndex(entries: SessionTreeEntry[], entryIndex: number, startIndex: number): number {
	for (let i = entryIndex; i >= startIndex; i--) {
		const entry = entries[i];
		if (entry.type === "branch_summary" || entry.type === "custom_message") return i;
		if (entry.type === "message") {
			const role = entry.message.role;
			if (role === "user" || role === "bashExecution") return i;
		}
	}
	return -1;
}

export interface CutPointResult {
	firstKeptEntryIndex: number;
	turnStartIndex: number;
	isSplitTurn: boolean;
}

export function findCutPoint(
	entries: SessionTreeEntry[],
	boundaryStart: number,
	boundaryEnd: number,
	targetKeepTokens: number,
): CutPointResult {
	const validCutPoints = findValidCutPoints(entries, boundaryStart, boundaryEnd);
	if (validCutPoints.length === 0) {
		return { firstKeptEntryIndex: boundaryStart, turnStartIndex: -1, isSplitTurn: false };
	}

	let accumulatedTokens = 0;
	let cutIndex: number | undefined;

	for (let i = entries.length - 1; i >= boundaryStart; i--) {
		const entry = entries[i];
		if (entry.type === "message") {
			accumulatedTokens += estimateTokens(entry.message as AgentMessage);
		}
		if (accumulatedTokens >= targetKeepTokens) {
			// Find the latest valid cut point at or before i (i is the first entry we want to keep)
			const candidate = [...validCutPoints].reverse().find((cp) => cp <= i);
			if (candidate !== undefined) cutIndex = candidate;
			break;
		}
	}

	// If we never hit the token target, fall back to keeping everything from boundaryStart
	if (cutIndex === undefined) {
		cutIndex = boundaryStart;
	}

	const turnStart = findTurnStartIndex(entries, cutIndex, boundaryStart);
	const isSplitTurn = turnStart !== -1 && turnStart < cutIndex;

	return { firstKeptEntryIndex: cutIndex, turnStartIndex: turnStart, isSplitTurn };
}
