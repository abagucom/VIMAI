import type {
	CompactionResult,
	SessionBeforeCompactResult,
} from "../plugins-tool-view/index.js";
import {
	compact,
	prepareCompaction,
} from "../plugins-tool-view/index.js";
import type { CompactionEntry } from "../session-storage-io/session-manager.js";
import { formatNoModelSelectedMessage } from "../system-core/auth-guidance.js";
import { getCompactionRequestAuth } from "../session-branch-models/model-selection.js";
import type { CompactionControllerContext } from "./compaction-control.js";

export async function runManualCompaction(
	ctx: CompactionControllerContext,
	abortController: AbortController,
	customInstructions?: string,
): Promise<CompactionResult> {
	const model = ctx.agent.state.model;
	if (!model) {
		throw new Error(formatNoModelSelectedMessage());
	}

	const { apiKey, headers } = await getCompactionRequestAuth(ctx.modelRegistry, ctx.agent, model);
	const pathEntries = ctx.sessionManager.getBranch();
	const settings = ctx.settingsManager.getCompactionSettings();

	const preparation = prepareCompaction(pathEntries, settings);
	if (!preparation) {
		const lastEntry = pathEntries[pathEntries.length - 1];
		if (lastEntry?.type === "compaction") {
			throw new Error("Already compacted");
		}
		throw new Error("Nothing to compact (session too small)");
	}

	let extensionCompaction: CompactionResult | undefined;
	let fromExtension = false;

	if (ctx.extensionRunner.hasHandlers("session_before_compact")) {
		const result = (await ctx.extensionRunner.emit({
			type: "session_before_compact",
			preparation,
			branchEntries: pathEntries,
			customInstructions,
			signal: abortController.signal,
		})) as SessionBeforeCompactResult | undefined;

		if (result?.cancel) {
			throw new Error("Compaction cancelled");
		}

		if (result?.compaction) {
			extensionCompaction = result.compaction;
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
		const result = await compact(
			preparation,
			model,
			apiKey,
			headers,
			customInstructions,
			abortController.signal,
			ctx.thinkingLevel,
			ctx.agent.streamFn,
		);
		summary = result.summary;
		firstKeptEntryId = result.firstKeptEntryId;
		tokensBefore = result.tokensBefore;
		details = result.details;
	}

	if (abortController.signal.aborted) {
		throw new Error("Compaction cancelled");
	}

	ctx.sessionManager.appendCompaction(summary, firstKeptEntryId, tokensBefore, details, fromExtension);
	const newEntries = ctx.sessionManager.getEntries();
	const sessionContext = ctx.sessionManager.buildSessionContext();
	ctx.agent.state.messages = sessionContext.messages;

	const savedCompactionEntry = newEntries.find((e) => e.type === "compaction" && e.summary === summary) as
		| CompactionEntry
		| undefined;

	if (ctx.extensionRunner && savedCompactionEntry) {
		await ctx.extensionRunner.emit({
			type: "session_compact",
			compactionEntry: savedCompactionEntry,
			fromExtension,
		});
	}

	return {
		summary,
		firstKeptEntryId,
		tokensBefore,
		details,
	};
}

