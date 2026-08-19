import {
	AgentHarnessError,
	type Model,
	type NavigateTreeResult,
	type PromptTemplate,
	type Session,
	type Skill,
	type ThinkingLevel,
} from "../agent-core/types.js";
import {
	collectEntriesForBranchSummary,
	generateBranchSummary,
} from "../harness-compaction/branch-summarization.js";
import {
	compact,
	DEFAULT_COMPACTION_SETTINGS,
	prepareCompaction,
} from "../harness-compaction-utils/compaction.js";
import { type AgentHarnessHandler } from "../harness-output-text/agent-harness-utils.js";
import { emitHook, emitOwn } from "./agent-harness-events.js";

export async function runCompaction<TSkill extends Skill, TPromptTemplate extends PromptTemplate>(
	session: Session,
	model: Model<any>,
	thinkingLevel: ThinkingLevel,
	handlers: Map<string, Set<AgentHarnessHandler>>,
	getApiKeyAndHeaders?: (model: Model<any>) => Promise<{ apiKey?: string; headers?: Record<string, string> } | undefined>,
	customInstructions?: string,
): Promise<{ summary: string; firstKeptEntryId: string; tokensBefore: number; details?: unknown }> {
	if (!model) throw new AgentHarnessError("invalid_state", "No model set for compaction");
	const auth = await getApiKeyAndHeaders?.(model);
	if (!auth?.apiKey) throw new AgentHarnessError("api_key_missing", "No auth available for compaction");
	const leafId = await session.getStorage().getLeafId();
	const branchEntries = await session.getStorage().getPathToRoot(leafId);
	const preparationResult = prepareCompaction(branchEntries, DEFAULT_COMPACTION_SETTINGS);
	if (!preparationResult.ok) throw preparationResult.error;
	const preparation = preparationResult.value;
	if (!preparation) throw new AgentHarnessError("compaction", "Nothing to compact");

	const hookResult = await emitHook(handlers, {
		type: "session_before_compact",
		preparation,
		signal: new AbortController().signal,
	});
	if (hookResult?.cancel) throw new AgentHarnessError("compaction", "Compaction cancelled");

	const provided = hookResult?.compaction;
	const compactResult = provided
		? { ok: true as const, value: provided }
		: await compact(
				preparation,
				model,
				auth.apiKey,
				auth.headers,
				customInstructions,
				undefined,
				thinkingLevel,
			);
	if (!compactResult.ok) throw compactResult.error;

	const result = compactResult.value;
	const entryId = await session.appendCustomEntry("compaction", {
		summary: result.summary,
		firstKeptEntryId: result.firstKeptEntryId,
		tokensBefore: result.tokensBefore,
		details: result.details,
		fromHook: provided !== undefined,
	});
	const entry = await session.getStorage().getEntry(entryId);
	if (entry?.type === "compaction") {
		await emitOwn<TSkill, TPromptTemplate>(handlers, { type: "session_compact", compactionEntry: entry, fromHook: provided !== undefined });
	}
	return result;
}

export async function runNavigateTree<TSkill extends Skill, TPromptTemplate extends PromptTemplate>(
	session: Session,
	model: Model<any>,
	handlers: Map<string, Set<AgentHarnessHandler>>,
	getApiKeyAndHeaders?: (model: Model<any>) => Promise<{ apiKey?: string; headers?: Record<string, string> } | undefined>,
	targetId?: string,
	options?: { summarize?: boolean; customInstructions?: string; replaceInstructions?: boolean; label?: string },
): Promise<NavigateTreeResult> {
	if (!targetId) throw new AgentHarnessError("invalid_argument", "targetId is required");
	const oldLeafId = await session.getStorage().getLeafId();
	if (oldLeafId === targetId) return { cancelled: false };
	const targetEntry = await session.getStorage().getEntry(targetId);
	if (!targetEntry) throw new AgentHarnessError("invalid_argument", `Entry ${targetId} not found`);

	const { entries, commonAncestorId } = await collectEntriesForBranchSummary(session, oldLeafId, targetId);
	const preparation = {
		targetId,
		oldLeafId,
		commonAncestorId,
		entriesToSummarize: entries,
		options,
	};
	const signal = new AbortController().signal;
	const hookResult = await emitHook(handlers, { type: "session_before_tree", preparation, signal });
	if (hookResult?.cancel) return { cancelled: true };

	let summaryEntry: NavigateTreeResult["summaryEntry"];
	let summaryText: string | undefined = hookResult?.summary?.summary;
	let summaryDetails: unknown = hookResult?.summary?.details;

	if (!summaryText && options?.summarize && entries.length > 0) {
		if (!model) throw new AgentHarnessError("invalid_state", "No model set for branch summary");
		const auth = await getApiKeyAndHeaders?.(model);
		if (!auth?.apiKey) throw new AgentHarnessError("api_key_missing", "No auth available for branch summary");
		const branchSummary = await generateBranchSummary(entries, {
			model,
			apiKey: auth.apiKey,
			headers: auth.headers,
			signal: new AbortController().signal,
			customInstructions: hookResult?.customInstructions ?? options?.customInstructions,
			replaceInstructions: hookResult?.replaceInstructions ?? options?.replaceInstructions,
		});
		if (!branchSummary.ok) {
			if (branchSummary.error.code === "aborted") return { cancelled: true };
			throw new AgentHarnessError("branch_summary", branchSummary.error.message);
		}
		summaryText = branchSummary.value.summary;
		summaryDetails = {
			readFiles: branchSummary.value.readFiles,
			modifiedFiles: branchSummary.value.modifiedFiles,
		};
	}

	let editorText: string | undefined;
	let newLeafId: string | null;
	if (targetEntry.type === "message" && targetEntry.message.role === "user") {
		newLeafId = targetEntry.parentId;
		const content = targetEntry.message.content;
		editorText =
			typeof content === "string"
				? content
				: content
						.filter((c: { type: string; text?: string }): c is { type: "text"; text: string } => c.type === "text")
						.map((c: { type: "text"; text: string }) => c.text)
						.join("");
	} else if (targetEntry.type === "custom_message") {
		newLeafId = targetEntry.parentId;
		editorText =
			typeof targetEntry.content === "string"
				? targetEntry.content
				: targetEntry.content
						.filter((c: { type: string; text?: string }): c is { type: "text"; text: string } => c.type === "text")
						.map((c: { type: "text"; text: string }) => c.text)
						.join("");
	} else {
		newLeafId = targetId;
	}

	await session.getStorage().setLeafId(newLeafId);
	let summaryId: string | undefined;
	if (summaryText) {
		summaryId = await session.appendCustomEntry("branch_summary", {
			summary: summaryText,
			details: summaryDetails,
			fromHook: hookResult?.summary !== undefined,
		});
	}
	if (summaryId) {
		const entry = await session.getStorage().getEntry(summaryId);
		if (entry?.type === "branch_summary") summaryEntry = entry;
	}

	await emitOwn<TSkill, TPromptTemplate>(handlers, {
		type: "session_tree",
		newLeafId: await session.getStorage().getLeafId(),
		oldLeafId,
		summaryEntry,
		fromHook: hookResult?.summary !== undefined,
	});

	return { cancelled: false, editorText, summaryEntry };
}
