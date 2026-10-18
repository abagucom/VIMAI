import type {
	Agent,
	ExtensionRunner,
	TreePreparation,
	SessionBeforeTreeResult,
} from "../plugins-tool-view/index.js";
import {
	collectEntriesForBranchSummary,
	generateBranchSummary,
} from "../plugins-tool-view/index.js";
import type { SessionManager, BranchSummaryEntry } from "../session-storage-io/session-manager.js";
import type { SettingsManager } from "../system-settings/settings-manager.js";
import type { ModelRegistry } from "../ai-models-registry/model-registry.js";
import { getRequiredRequestAuth } from "../session-branch-models/model-selection.js";
import { extractUserMessageText } from "../session-branch-queue/skill-executor.js";

export interface TreeNavigationContext {
	agent: Agent;
	sessionManager: SessionManager;
	settingsManager: SettingsManager;
	modelRegistry: ModelRegistry;
	extensionRunner: ExtensionRunner;
	setBranchSummaryAbortController: (controller: AbortController | undefined) => void;
}

export async function navigateTree(
	ctx: TreeNavigationContext,
	targetId: string,
	options: { summarize?: boolean; customInstructions?: string; replaceInstructions?: boolean; label?: string } = {},
): Promise<{ editorText?: string; cancelled: boolean; aborted?: boolean; summaryEntry?: BranchSummaryEntry }> {
	const oldLeafId = ctx.sessionManager.getLeafId();

	if (targetId === oldLeafId) {
		return { cancelled: false };
	}

	const model = ctx.agent.state.model;
	if (options.summarize && !model) {
		throw new Error("No model available for summarization");
	}

	const targetEntry = ctx.sessionManager.getEntry(targetId);
	if (!targetEntry) {
		throw new Error(`Entry ${targetId} not found`);
	}

	const { entries: entriesToSummarize, commonAncestorId } = ((collectEntriesForBranchSummary as any) || (() => ({ entries: [] })))(
		ctx.sessionManager,
		oldLeafId,
		targetId,
	);

	let customInstructions = options.customInstructions;
	let replaceInstructions = options.replaceInstructions;
	let label = options.label;

	const preparation: TreePreparation = {
		targetId,
		oldLeafId,
		commonAncestorId,
		entriesToSummarize,
		userWantsSummary: options.summarize ?? false,
		customInstructions,
		replaceInstructions,
		label,
	};

	const abortController = new AbortController();
	ctx.setBranchSummaryAbortController(abortController);

	try {
		let extensionSummary: { summary: string; details?: unknown } | undefined;
		let fromExtension = false;

		if (ctx.extensionRunner.hasHandlers("session_before_tree")) {
			const result = (await ctx.extensionRunner.emit({
				type: "session_before_tree",
				preparation,
				signal: abortController.signal,
			})) as SessionBeforeTreeResult | undefined;

			if (result?.cancel) {
				return { cancelled: true };
			}

			if (result?.summary && options.summarize) {
				extensionSummary = result.summary;
				fromExtension = true;
			}

			if (result?.customInstructions !== undefined) {
				customInstructions = result.customInstructions;
			}
			if (result?.replaceInstructions !== undefined) {
				replaceInstructions = result.replaceInstructions;
			}
			if (result?.label !== undefined) {
				label = result.label;
			}
		}

		let summaryText: string | undefined;
		let summaryDetails: unknown;
		if (options.summarize && entriesToSummarize.length > 0 && !extensionSummary) {
			const selectedModel = model!;
			const { apiKey, headers } = await getRequiredRequestAuth(ctx.modelRegistry, selectedModel);
			const branchSummarySettings = ctx.settingsManager.getBranchSummarySettings();
			const result = await ((generateBranchSummary as any) || (async () => ({})))(entriesToSummarize, {
				model: selectedModel,
				apiKey,
				headers,
				signal: abortController.signal,
				customInstructions,
				replaceInstructions,
				reserveTokens: branchSummarySettings.reserveTokens,
			});
			if (result.aborted) {
				return { cancelled: true, aborted: true };
			}
			if (result.error) {
				throw new Error(result.error);
			}
			summaryText = result.summary;
			summaryDetails = {
				readFiles: result.readFiles || [],
				modifiedFiles: result.modifiedFiles || [],
			};
		} else if (extensionSummary) {
			summaryText = extensionSummary.summary;
			summaryDetails = extensionSummary.details;
		}

		let newLeafId: string | null;
		let editorText: string | undefined;

		if (targetEntry.type === "message" && targetEntry.message.role === "user") {
			newLeafId = targetEntry.parentId;
			editorText = extractUserMessageText(targetEntry.message.content);
		} else if (targetEntry.type === ("custom_message" as any)) {
			newLeafId = targetEntry.parentId;
			editorText = (targetEntry as any).content.join("");
		} else {
			newLeafId = targetId;
		}

		let summaryEntry: BranchSummaryEntry | undefined;
		if (summaryText) {
			const summaryId = ctx.sessionManager.branchWithSummary(
				newLeafId,
				summaryText,
				summaryDetails,
				fromExtension,
			);
			summaryEntry = ctx.sessionManager.getEntry(summaryId) as BranchSummaryEntry;

			if (label) {
				ctx.sessionManager.appendLabelChange(summaryId, label);
			}
		} else if (newLeafId === null) {
			ctx.sessionManager.resetLeaf();
		} else {
			ctx.sessionManager.branch(newLeafId);
		}

		if (label && !summaryText) {
			ctx.sessionManager.appendLabelChange(targetId, label);
		}

		const sessionContext = ctx.sessionManager.buildSessionContext();
		ctx.agent.state.messages = sessionContext.messages;

		await ctx.extensionRunner.emit({
			type: "session_tree",
			newLeafId: ctx.sessionManager.getLeafId(),
			oldLeafId,
			summaryEntry,
			fromExtension: summaryText ? fromExtension : undefined,
		});

		return { editorText, cancelled: false, summaryEntry };
	} finally {
		ctx.setBranchSummaryAbortController(undefined);
	}
}

export function getUserMessagesForForking(sessionManager: SessionManager): Array<{ entryId: string; text: string }> {
	const entries = sessionManager.getEntries();
	const result: Array<{ entryId: string; text: string }> = [];

	for (const entry of entries) {
		if (entry.type !== "message") continue;
		if (entry.message.role !== "user") continue;

		const text = extractUserMessageText(entry.message.content);
		if (text) {
			result.push({ entryId: entry.id, text });
		}
	}

	return result;
}
