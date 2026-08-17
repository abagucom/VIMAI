import { normalizePath } from "../../../../../utils/fs/paths.ts";
import { DEFAULT_HTTP_IDLE_TIMEOUT_MS, parseHttpIdleTimeoutMs } from "../http-dispatcher.js";
import type { Settings } from "./settings-manager-types.js";

export function getSessionDir(settings: Settings): string | undefined {
	const dir = settings.sessionDir;
	return dir ? normalizePath(dir) : dir;
}

export function getCompactionSettings(settings: Settings): { enabled: boolean; reserveTokens: number; keepRecentTokens: number } {
	return {
		enabled: settings.compaction?.enabled ?? true,
		reserveTokens: settings.compaction?.reserveTokens ?? 16384,
		keepRecentTokens: settings.compaction?.keepRecentTokens ?? 20000,
	};
}

export function getBranchSummarySettings(settings: Settings): { reserveTokens: number; skipPrompt: boolean } {
	return {
		reserveTokens: settings.branchSummary?.reserveTokens ?? 16384,
		skipPrompt: settings.branchSummary?.skipPrompt ?? false,
	};
}

export function getRetrySettings(settings: Settings): { enabled: boolean; maxRetries: number; baseDelayMs: number } {
	return {
		enabled: settings.retry?.enabled ?? true,
		maxRetries: settings.retry?.maxRetries ?? 3,
		baseDelayMs: settings.retry?.baseDelayMs ?? 2000,
	};
}

export function getHttpIdleTimeoutMs(settings: Settings): number {
	const value = settings.httpIdleTimeoutMs;
	const timeoutMs = parseHttpIdleTimeoutMs(value);
	if (timeoutMs !== undefined) return timeoutMs;
	if (value !== undefined) throw new Error(`Invalid httpIdleTimeoutMs setting: ${String(value)}`);
	return DEFAULT_HTTP_IDLE_TIMEOUT_MS;
}

export function getProviderRetrySettings(settings: Settings): { timeoutMs?: number; maxRetries?: number; maxRetryDelayMs: number } {
	return {
		timeoutMs: settings.retry?.provider?.timeoutMs,
		maxRetries: settings.retry?.provider?.maxRetries,
		maxRetryDelayMs: settings.retry?.provider?.maxRetryDelayMs ?? 60000,
	};
}

export function getImageWidthCells(settings: Settings): number {
	const width = settings.terminal?.imageWidthCells;
	if (typeof width !== "number" || !Number.isFinite(width)) return 60;
	return Math.max(1, Math.floor(width));
}

export function getClearOnShrink(settings: Settings): boolean {
	if (settings.terminal?.clearOnShrink !== undefined) return settings.terminal.clearOnShrink;
	return process.env.PI_CLEAR_ON_SHRINK === "1";
}

export function getTreeFilterMode(settings: Settings): "default" | "no-tools" | "user-only" | "labeled-only" | "all" {
	const mode = settings.treeFilterMode;
	const valid = ["default", "no-tools", "user-only", "labeled-only", "all"];
	return mode && valid.includes(mode) ? mode : "default";
}
