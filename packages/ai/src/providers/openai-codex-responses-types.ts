import type { ModelThinkingLevel, StreamOptions } from "../types.js";

export const DEFAULT_CODEX_BASE_URL = "https://chatgpt.com/backend-api";
export const JWT_CLAIM_PATH = "https://api.openai.com/auth" as const;
export const OPENAI_BETA_RESPONSES_WEBSOCKETS = "responses_websockets=2025-02-13,responses=experimental";
export const DEFAULT_MAX_RETRIES = 3;
export const BASE_DELAY_MS = 1000;
export const CODEX_TOOL_CALL_PROVIDERS = new Set(["openai", "openai-codex", "opencode"]);
export const WEBSOCKET_MESSAGE_TOO_BIG_CLOSE_CODE = 1009;

export interface OpenAICodexWebSocketDebugStats {
	requests: number;
	connectionsCreated: number;
	connectionsReused: number;
	cachedContextRequests: number;
	storeTrueRequests: number;
	fullContextRequests: number;
	deltaRequests: number;
	lastInputItems: number;
	lastDeltaInputItems?: number;
	lastPreviousResponseId?: string;
}

const debugStatsMap = new Map<string, OpenAICodexWebSocketDebugStats>();

export function getOpenAICodexWebSocketDebugStats(sessionId: string): OpenAICodexWebSocketDebugStats | undefined {
	return debugStatsMap.get(sessionId);
}

export function resetOpenAICodexWebSocketDebugStats(sessionId?: string): void {
	if (sessionId) debugStatsMap.delete(sessionId);
	else debugStatsMap.clear();
}

export function closeOpenAICodexWebSocketSessions(): void {
	// Clean up websocket connections
}

export const CODEX_RESPONSE_STATUSES = new Set<CodexResponseStatus>([
	"completed",
	"incomplete",
	"failed",
	"cancelled",
	"in_progress",
	"queued",
]);

export interface OpenAICodexResponsesOptions extends StreamOptions {
	serviceTier?: "auto" | "default" | "flex" | "priority";
	reasoningEffort?: ModelThinkingLevel;
}

export type CodexResponseStatus =
	| "completed"
	| "incomplete"
	| "failed"
	| "cancelled"
	| "in_progress"
	| "queued";

export interface RequestBody {
	model: string;
	instructions?: string;
	input: unknown[];
	tools?: unknown[];
	stream?: boolean;
	tool_choice?: unknown;
	reasoning?: { effort?: string };
	store?: boolean;
	service_tier?: string;
}

export function isRetryableError(status: number, errorText: string): boolean {
	if (status >= 500 && status <= 599) return true;
	if (status === 429) return true;
	if (status === 408) return true;
	const lower = errorText.toLowerCase();
	return lower.includes("rate limit") || lower.includes("timeout") || lower.includes("temporarily unavailable");
}

export function sleep(ms: number, signal?: AbortSignal): Promise<void> {
	return new Promise((resolve, reject) => {
		if (signal?.aborted) {
			reject(new Error("Aborted"));
			return;
		}

		const timer = setTimeout(() => {
			signal?.removeEventListener("abort", onAbort);
			resolve();
		}, ms);

		function onAbort() {
			clearTimeout(timer);
			reject(new Error("Aborted"));
		}

		signal?.addEventListener("abort", onAbort, { once: true });
	});
}

export class CodexApiError extends Error {
	status: number;
	responseText: string;

	constructor(message: string, status: number, responseText: string) {
		super(message);
		this.name = "CodexApiError";
		this.status = status;
		this.responseText = responseText;
	}
}
