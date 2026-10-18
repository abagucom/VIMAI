import type { Transport } from "../system-layout/messages.js";

export interface CompactionSettings {
	enabled?: boolean;
	reserveTokens?: number;
	keepRecentTokens?: number;
}

export interface BranchSummarySettings {
	reserveTokens?: number;
	skipPrompt?: boolean;
}

export interface ProviderRetrySettings {
	timeoutMs?: number;
	maxRetries?: number;
	maxRetryDelayMs?: number;
}

export interface RetrySettings {
	enabled?: boolean;
	maxRetries?: number;
	baseDelayMs?: number;
	provider?: ProviderRetrySettings;
}

export interface TerminalSettings {
	showImages?: boolean;
	imageWidthCells?: number;
	clearOnShrink?: boolean;
	showTerminalProgress?: boolean;
}

export interface ImageSettings {
	autoResize?: boolean;
	blockImages?: boolean;
}

export interface ThinkingBudgetsSettings {
	minimal?: number;
	low?: number;
	medium?: number;
	high?: number;
	xhigh?: number;
}

export interface MarkdownSettings {
	codeBlockIndent?: string;
}

export interface WarningSettings {
	[warningId: string]: boolean;
}

export type TransportSetting = Transport;

export type PackageSource =
	| string
	| {
			source: string;
			name?: string;
			version?: string;
			path?: string;
			extensions?: string[];
			skills?: string[];
			prompts?: string[];
			themes?: string[];
	  };

export interface Settings {
	lastChangelogVersion?: string;
	sessionDir?: string;
	defaultProvider?: string;
	defaultModel?: string;
	steeringMode?: "all" | "one-at-a-time";
	followUpMode?: "all" | "one-at-a-time";
	theme?: string;
	defaultThinkingLevel?: "off" | "minimal" | "low" | "medium" | "high" | "xhigh";
	transport?: TransportSetting;
	compaction?: CompactionSettings;
	branchSummary?: BranchSummarySettings;
	retry?: RetrySettings;
	httpIdleTimeoutMs?: number;
	hideThinkingBlock?: boolean;
	shellPath?: string;
	quietStartup?: boolean;
	shellCommandPrefix?: string;
	npmCommand?: string[];
	collapseChangelog?: boolean;
	enableInstallTelemetry?: boolean;
	packages?: PackageSource[];
	extensions?: string[];
	skills?: string[];
	prompts?: string[];
	themes?: string[];
	enableSkillCommands?: boolean;
	thinkingBudgets?: ThinkingBudgetsSettings;
	terminal?: TerminalSettings;
	images?: ImageSettings;
	enabledModels?: string[];
	doubleEscapeAction?: "fork" | "tree" | "none";
	treeFilterMode?: "default" | "no-tools" | "user-only" | "labeled-only" | "all";
	showHardwareCursor?: boolean;
	editorPaddingX?: number;
	autocompleteMaxVisible?: number;
	markdown?: MarkdownSettings;
	warnings?: WarningSettings;
}

export type SettingsScope = "global" | "project";

export interface SettingsStorage {
	withLock(scope: SettingsScope, fn: (current: string | undefined) => string | undefined): void;
}

export interface SettingsError {
	scope: SettingsScope;
	error: Error;
}

export function getBranchSummarySettings(settings: Settings): BranchSummarySettings {
	return settings.branchSummary ?? {};
}

export function getClearOnShrink(settings: Settings): boolean {
	return settings.terminal?.clearOnShrink ?? false;
}

export function getCompactionSettings(settings: Settings): CompactionSettings {
	return settings.compaction ?? {};
}

export function getHttpIdleTimeoutMs(settings: Settings): number {
	return settings.httpIdleTimeoutMs ?? 30000;
}

export function getImageWidthCells(settings: Settings): number {
	return settings.terminal?.imageWidthCells ?? 80;
}

export function getProviderRetrySettings(settings: Settings): ProviderRetrySettings {
	return settings.retry?.provider ?? {};
}

export function getRetrySettings(settings: Settings): RetrySettings {
	return settings.retry ?? {};
}

export function getSessionDir(settings: Settings): string | undefined {
	return settings.sessionDir;
}

export function getTreeFilterMode(settings: Settings): string {
	return settings.treeFilterMode ?? "default";
}
