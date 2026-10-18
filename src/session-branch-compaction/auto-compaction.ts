import type { AssistantMessage } from "@earendil-works/vimai-ai";
import { isContextOverflow, streamSimple } from "@earendil-works/vimai-ai";
import type {
	CompactionResult,
	SessionBeforeCompactResult,
} from "../plugins-tool-view/index.js";
import {
	calculateContextTokens,
	compact,
	estimateContextTokens,
	prepareCompaction,
	shouldCompact,
} from "../plugins-tool-view/index.js";
import { getLatestCompactionEntry } from "../session-storage-io/session-manager.js";
import type { CompactionEntry } from "../session-storage-io/session-manager.js";
import { getCompactionRequestAuth } from "../session-branch-models/model-selection.js";
import type { CompactionControllerContext } from "./compaction-control.js";

export async function checkCompaction(
	ctx: CompactionControllerContext,
	assistantMessage: AssistantMessage,
	overflowRecoveryAttempted: { value: boolean },
	runAutoCompactionFn: (reason: "overflow" | "threshold", willRetry: boolean) => Promise<boolean>,
	skipAbortedCheck = true,
): Promise<boolean> {
	const settings = ctx.settingsManager.getCompactionSettings();
	if (!settings.enabled) return false;

	if (skipAbortedCheck && assistantMessage.stopReason === "aborted") return false;

	const model = ctx.agent.state.model;
	const contextWindow = model?.contextWindow ?? 0;

	const sameModel =
		model && assistantMessage.provider === model.provider && assistantMessage.model === model.id;

	const compactionEntry = getLatestCompactionEntry(ctx.sessionManager.getBranch());
	const assistantIsFromBeforeCompaction =
		compactionEntry !== null && assistantMessage.timestamp <= new Date(compactionEntry.timestamp).getTime();
	if (assistantIsFromBeforeCompaction) {
		return false;
	}

	if (sameModel && isContextOverflow(assistantMessage, contextWindow)) {
		if (overflowRecoveryAttempted.value) {
			ctx.emit({
				type: "compaction_end",
				reason: "overflow",
				result: undefined,
				aborted: false,
				willRetry: false,
				errorMessage:
					"Context overflow recovery failed after one compact-and-retry attempt. Try reducing context or switching to a larger-context model.",
			});
			return false;
		}

		overflowRecoveryAttempted.value = true;
		const messages = ctx.agent.state.messages;
		if (messages.length > 0 && messages[messages.length - 1].role === "assistant") {
			ctx.agent.state.messages = messages.slice(0, -1);
		}
		return await runAutoCompactionFn("overflow", true);
	}

	let contextTokens: number;
	if (assistantMessage.stopReason === "error") {
		const messages = ctx.agent.state.messages;
		const estimate = estimateContextTokens(messages);
		if (estimate.lastUsageIndex === null) return false;
		const usageMsg = messages[estimate.lastUsageIndex];
		if (
			compactionEntry &&
			usageMsg.role === "assistant" &&
			(usageMsg as AssistantMessage).timestamp <= new Date(compactionEntry.timestamp).getTime()
		) {
			return false;
		}
		contextTokens = estimate.tokens;
	} else {
		contextTokens = calculateContextTokens(assistantMessage.usage);
	}
	if (shouldCompact(contextTokens, contextWindow, settings)) {
		return await runAutoCompactionFn("threshold", false);
	}
	return false;
}

export async function executeAutoCompaction(
	ctx: CompactionControllerContext,
	reason: "overflow" | "threshold",
	willRetry: boolean,
	abortController: AbortController,
): Promise<boolean> {
	const settings = ctx.settingsManager.getCompactionSettings();
	ctx.emit({ type: "compaction_start", reason });

	try {
		const model = ctx.agent.state.model;
		if (!model) {
			ctx.emit({ type: "compaction_end", reason, result: undefined, aborted: false, willRetry: false });
			return false;
		}

		let apiKey: string | undefined;
		let headers: Record<string, string> | undefined;
		if (ctx.agent.streamFn === streamSimple) {
			const authResult = await ctx.modelRegistry.getApiKeyAndHeaders(model);
			if (!authResult.ok || !authResult.apiKey) {
				ctx.emit({ type: "compaction_end", reason, result: undefined, aborted: false, willRetry: false });
				return false;
			}
			apiKey = authResult.apiKey;
			headers = authResult.headers;
		} else {
			({ apiKey, headers } = await getCompactionRequestAuth(ctx.modelRegistry, ctx.agent, model));
		}

		const pathEntries = ctx.sessionManager.getBranch();
		const preparation = prepareCompaction(pathEntries, settings);
		if (!preparation) {
			ctx.emit({ type: "compaction_end", reason, result: undefined, aborted: false, willRetry: false });
			return false;
		}

		let extensionCompaction: CompactionResult | undefined;
		let fromExtension = false;

		if (ctx.extensionRunner.hasHandlers("session_before_compact")) {
			const extensionResult = (await ctx.extensionRunner.emit({
				type: "session_before_compact",
				preparation,
				branchEntries: pathEntries,
				customInstructions: undefined,
				signal: abortController.signal,
			})) as SessionBeforeCompactResult | undefined;

			if (extensionResult?.cancel) {
				ctx.emit({ type: "compaction_end", reason, result: undefined, aborted: true, willRetry: false });
				return false;
			}
			if (extensionResult?.compaction) {
				extensionCompaction = extensionResult.compaction;
				fromExtension = true;
			}
		}

		let summary: string;
		let firstKeptEntryId: string;
		let tokensBefore: number;
		let details: unknown;

		if (extensionCompaction) {
			summary = extensionCompaction.summary;
			firstKeptEntryId = extensionCompaction.firstKeptEntryId;
			tokensBefore = extensionCompaction.tokensBefore;
			details = extensionCompaction.details;
		} else {
			const compactResult = await compact(
				preparation,
				model,
				apiKey,
				headers,
				undefined,
				abortController.signal,
				ctx.thinkingLevel,
				ctx.agent.streamFn,
			);
			summary = compactResult.summary;
			firstKeptEntryId = compactResult.firstKeptEntryId;
			tokensBefore = compactResult.tokensBefore;
			details = compactResult.details;
		}

		if (abortController.signal.aborted) {
			ctx.emit({ type: "compaction_end", reason, result: undefined, aborted: true, willRetry: false });
			return false;
		}

		ctx.sessionManager.appendCompaction(summary, firstKeptEntryId, tokensBefore, details, fromExtension);
		const newEntries = ctx.sessionManager.getEntries();
		const sessionContext = ctx.sessionManager.buildSessionContext();
		ctx.agent.state.messages = sessionContext.messages;

		const savedCompactionEntry = newEntries.find((e) => e.type === "compaction" && e.summary === summary) as CompactionEntry | undefined;
		if (ctx.extensionRunner && savedCompactionEntry) {
			await ctx.extensionRunner.emit({ type: "session_compact", compactionEntry: savedCompactionEntry, fromExtension });
		}

		const result: CompactionResult = { summary, firstKeptEntryId, tokensBefore, details };
		ctx.emit({ type: "compaction_end", reason, result, aborted: false, willRetry });

		if (willRetry) {
			const messages = ctx.agent.state.messages;
			const lastMsg = messages[messages.length - 1];
			if (lastMsg?.role === "assistant" && (lastMsg as AssistantMessage).stopReason === "error") {
				ctx.agent.state.messages = messages.slice(0, -1);
			}
			return true;
		}

		return ctx.agent.hasQueuedMessages();
	} catch (error) {
		const errorMessage = error instanceof Error ? error.message : "compaction failed";
		ctx.emit({
			type: "compaction_end",
			reason,
			result: undefined,
			aborted: false,
			willRetry: false,
			errorMessage:
				reason === "overflow"
					? `Context overflow recovery failed: ${errorMessage}`
					: `Auto-compaction failed: ${errorMessage}`,
		});
		return false;
	}
}

