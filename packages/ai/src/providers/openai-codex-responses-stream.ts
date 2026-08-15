import { AssistantMessageEventStream } from "../utils/event-stream.ts";
import type { AssistantMessage, Context, Model, SimpleStreamOptions, StreamFunction } from "../types.ts";
import { clampThinkingLevel } from "../models.ts";
import { buildBaseOptions } from "./simple-options.ts";
import { getEnvApiKey } from "../env-api-keys.ts";
import { headersToRecord } from "../utils/headers.ts";
import { buildSSEHeaders, buildWebSocketHeaders, createCodexRequestId, extractAccountId, parseErrorResponse } from "./openai-codex-responses-auth.ts";
import { applyServiceTierPricing, buildRequestBody, resolveCodexServiceTier, resolveCodexUrl, resolveCodexWebSocketUrl } from "./openai-codex-responses-helpers.ts";
import {
	BASE_DELAY_MS,
	CodexApiError,
	DEFAULT_MAX_RETRIES,
	isRetryableError,
	sleep,
	type OpenAICodexResponsesOptions,
	type RequestBody,
} from "./openai-codex-responses-types.ts";
import { parseSSEResponsesStream, processResponsesStream } from "./openai-responses-shared.ts";
import { isWebSocketSseFallbackActive, processWebSocketStream } from "./openai-codex-responses-ws.ts";

export const streamOpenAICodexResponses: StreamFunction<"openai-codex-responses", OpenAICodexResponsesOptions> = (
	model: Model<"openai-codex-responses">,
	context: Context,
	options?: OpenAICodexResponsesOptions,
): AssistantMessageEventStream => {
	const stream = new AssistantMessageEventStream();

	(async () => {
		const output: AssistantMessage = {
			role: "assistant",
			content: [],
			api: "openai-codex-responses" as any,
			provider: model.provider,
			model: model.id,
			usage: {
				input: 0,
				output: 0,
				cacheRead: 0,
				cacheWrite: 0,
				totalTokens: 0,
				cost: { input: 0, output: 0, cacheRead: 0, cacheWrite: 0, total: 0 },
			},
			stopReason: "stop",
			timestamp: Date.now(),
		};

		try {
			const apiKey = options?.apiKey || getEnvApiKey(model.provider) || "";
			if (!apiKey) {
				throw new Error(`No API key for provider: ${model.provider}`);
			}

			const accountId = extractAccountId(apiKey);
			let body = buildRequestBody(model, context, options);
			const nextBody = await options?.onPayload?.(body, model);
			if (nextBody !== undefined) {
				body = nextBody as RequestBody;
			}
			const sseHeaders = buildSSEHeaders(model.headers, options?.headers, accountId, apiKey, options?.sessionId);
			const bodyJson = JSON.stringify(body);

			const transport = options?.transport;
			const useWebSocket =
				(transport === "websocket" ||
					transport === "websocket-cached" ||
					(transport === "auto" && Boolean(options?.sessionId))) &&
				!isWebSocketSseFallbackActive(options?.sessionId);

			if (useWebSocket) {
				const wsHeaders = buildWebSocketHeaders(
					model.headers,
					options?.headers,
					accountId,
					apiKey,
					createCodexRequestId(),
				);
				await processWebSocketStream(
					resolveCodexWebSocketUrl(model.baseUrl),
					body,
					wsHeaders,
					output,
					stream,
					model,
					() => {},
					options,
				);
				if (options?.signal?.aborted) {
					throw new Error("Request was aborted");
				}
				stream.push({
					type: "done",
					reason: output.stopReason as "stop" | "length" | "toolUse",
					message: output,
				});
				stream.end();
				return;
			}

			let response: Response | undefined;
			let lastError: Error | undefined;
			const maxRetries = options?.maxRetries ?? DEFAULT_MAX_RETRIES;

			for (let attempt = 0; attempt <= maxRetries; attempt++) {
				if (options?.signal?.aborted) {
					throw new Error("Request was aborted");
				}

				try {
					response = await fetch(resolveCodexUrl(model.baseUrl), {
						method: "POST",
						headers: sseHeaders,
						body: bodyJson,
						signal: options?.signal,
					});
					await options?.onResponse?.(
						{ status: response.status, headers: headersToRecord(response.headers) },
						model,
					);

					if (response.ok) {
						break;
					}

					const errorText = await response.text();
					if (attempt < maxRetries && isRetryableError(response.status, errorText)) {
						let delayMs = BASE_DELAY_MS * 2 ** attempt;
						const retryAfterMs = response.headers.get("retry-after-ms");
						if (retryAfterMs !== null) {
							const millis = Number(retryAfterMs);
							if (Number.isFinite(millis)) delayMs = Math.max(0, millis);
						} else {
							const retryAfter = response.headers.get("retry-after");
							if (retryAfter !== null) {
								const seconds = Number(retryAfter);
								if (Number.isFinite(seconds)) {
									delayMs = Math.max(0, seconds * 1000);
								} else {
									const dateMs = Date.parse(retryAfter);
									if (!Number.isNaN(dateMs)) {
										delayMs = Math.max(0, dateMs - Date.now());
									}
								}
							}
						}
						await sleep(delayMs, options?.signal);
						continue;
					}

					const fakeResponse = new Response(errorText, {
						status: response.status,
						statusText: response.statusText,
					});
					const info = await parseErrorResponse(fakeResponse);
					throw new Error(info.friendlyMessage || info.message);
				} catch (error) {
					if (error instanceof Error && (error.name === "AbortError" || error.message === "Request was aborted")) {
						throw new Error("Request was aborted");
					}
					lastError = error instanceof Error ? error : new Error(String(error));
					if (attempt < maxRetries && !lastError.message.includes("usage limit")) {
						const delayMs = BASE_DELAY_MS * 2 ** attempt;
						await sleep(delayMs, options?.signal);
						continue;
					}
					throw lastError;
				}
			}

			if (!response?.ok) {
				throw lastError ?? new Error("Failed after retries");
			}

			if (!response.body) {
				throw new Error("No response body");
			}

			stream.push({ type: "start", partial: output });
			await processResponsesStream(parseSSEResponsesStream(response.body), output, stream, model, {
				serviceTier: options?.serviceTier,
				resolveServiceTier: (respTier, reqTier) => resolveCodexServiceTier(respTier ?? undefined, reqTier ?? undefined),
				applyServiceTierPricing: (usage, serviceTier) => applyServiceTierPricing(usage, serviceTier as any, model),
			});

			if (options?.signal?.aborted) {
				throw new Error("Request was aborted");
			}

			stream.push({ type: "done", reason: output.stopReason as "stop" | "length" | "toolUse", message: output });
			stream.end();
		} catch (error) {
			for (const block of output.content) {
				delete (block as { partialJson?: string }).partialJson;
			}
			output.stopReason = options?.signal?.aborted ? "aborted" : "error";
			output.errorMessage = error instanceof Error ? error.message : String(error);
			stream.push({ type: "error", reason: output.stopReason, error: output });
			stream.end();
		}
	})();

	return stream;
};

export const streamSimpleOpenAICodexResponses: StreamFunction<"openai-codex-responses", SimpleStreamOptions> = (
	model: Model<"openai-codex-responses">,
	context: Context,
	options?: SimpleStreamOptions,
): AssistantMessageEventStream => {
	const apiKey = options?.apiKey || getEnvApiKey(model.provider);
	if (!apiKey) {
		throw new Error(`No API key for provider: ${model.provider}`);
	}

	const base = buildBaseOptions(model, options, apiKey);
	const clampedReasoning = options?.reasoning ? clampThinkingLevel(model, options.reasoning) : undefined;
	const reasoningEffort = clampedReasoning === "off" ? undefined : clampedReasoning;

	return streamOpenAICodexResponses(model, context, {
		...base,
		reasoningEffort,
	} satisfies OpenAICodexResponsesOptions);
};
