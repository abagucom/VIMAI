import type { AssistantMessage, Model } from "@earendil-works/vimai-ai";
import { isContextOverflow } from "@earendil-works/vimai-ai";
import type { Agent, AgentEvent } from "../plugins-tool-view/index.js";
import type { SettingsManager } from "../system-settings/settings-manager.js";
import { sleep } from "../utils-more/sleep.js";

export function isRetryableError(message: AssistantMessage, model?: Model<any>): boolean {
	if (message.stopReason !== "error" || !message.errorMessage) return false;

	const contextWindow = model?.contextWindow ?? 0;
	if (isContextOverflow(message, contextWindow)) return false;

	const err = message.errorMessage;
	return /overloaded|provider.?returned.?error|rate.?limit|too many requests|429|500|502|503|504|service.?unavailable|server.?error|internal.?error|network.?error|connection.?error|connection.?refused|connection.?lost|websocket.?closed|websocket.?error|other side closed|fetch failed|upstream.?connect|reset before headers|socket hang up|ended without|stream ended before message_stop|http2 request did not get a response|timed? out|timeout|terminated|retry delay/i.test(
		err,
	);
}

export function willRetryAfterAgentEnd(
	event: Extract<AgentEvent, { type: "agent_end" }>,
	retryAttempt: number,
	settingsManager: SettingsManager,
	model?: Model<any>,
): boolean {
	const settings = settingsManager.getRetrySettings();
	if (!settings.enabled || retryAttempt >= settings.maxRetries) {
		return false;
	}

	for (let i = event.messages.length - 1; i >= 0; i--) {
		const message = event.messages[i];
		if (message.role === "assistant") {
			return isRetryableError(message as AssistantMessage, model);
		}
	}
	return false;
}

export class RetryController {
	private _retryAbortController: AbortController | undefined = undefined;
	private _retryAttempt = 0;

	get retryAttempt(): number {
		return this._retryAttempt;
	}

	resetAttempt(): void {
		this._retryAttempt = 0;
	}

	decrementAttempt(): void {
		if (this._retryAttempt > 0) this._retryAttempt--;
	}

	abortRetry(): void {
		this._retryAbortController?.abort();
	}

	get isRetrying(): boolean {
		return this._retryAbortController !== undefined;
	}

	async prepareRetry(
		message: AssistantMessage,
		agent: Agent,
		settingsManager: SettingsManager,
		emit: (event: any) => void,
	): Promise<boolean> {
		const settings = settingsManager.getRetrySettings();
		if (!settings.enabled) {
			return false;
		}

		this._retryAttempt++;

		if (this._retryAttempt > settings.maxRetries) {
			this._retryAttempt--;
			return false;
		}

		const delayMs = settings.baseDelayMs * 2 ** (this._retryAttempt - 1);

		emit({
			type: "auto_retry_start",
			attempt: this._retryAttempt,
			maxAttempts: settings.maxRetries,
			delayMs,
			errorMessage: message.errorMessage || "Unknown error",
		});

		const messages = agent.state.messages;
		if (messages.length > 0 && messages[messages.length - 1].role === "assistant") {
			agent.state.messages = messages.slice(0, -1);
		}

		this._retryAbortController = new AbortController();
		try {
			await ((sleep as any) || (async () => {}))(delayMs, this._retryAbortController.signal);
		} catch {
			const attempt = this._retryAttempt;
			this._retryAttempt = 0;
			emit({
				type: "auto_retry_end",
				success: false,
				attempt,
				finalError: "Retry cancelled",
			});
			return false;
		} finally {
			this._retryAbortController = undefined;
		}

		return true;
	}
}

