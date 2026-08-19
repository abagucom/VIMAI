import type { Message, TextContent } from "@earendil-works/vimai-ai";
import type { BashExecutionMessage, CustomMessage } from "../../packages/agent/src/harness-output-text/messages.js";
import { generateId } from "../session-storage-io/session-manager-migration.js";
import type {
	BranchSummaryEntry,
	CompactionEntry,
	CustomEntry,
	CustomMessageEntry,
	LabelEntry,
	ModelChangeEntry,
	SessionEntry,
	SessionInfoEntry,
	SessionMessageEntry,
	ThinkingLevelChangeEntry,
} from "../session-storage-io/session-manager-types.js";

export interface AppendState {
	byId: Map<string, SessionEntry>;
	leafId: string | null;
	_appendEntry: (entry: SessionEntry) => void;
	labelsById?: Map<string, string>;
	labelTimestampsById?: Map<string, string>;
}

export function appendMessageEntry(
	state: AppendState,
	message: Message | CustomMessage | BashExecutionMessage,
): string {
	const entry: SessionMessageEntry = {
		type: "message",
		id: generateId(state.byId),
		parentId: state.leafId,
		timestamp: new Date().toISOString(),
		message: message as any,
	};
	state._appendEntry(entry);
	return entry.id;
}

export function appendThinkingLevelChangeEntry(
	state: AppendState,
	thinkingLevel: string,
): string {
	const entry: ThinkingLevelChangeEntry = {
		type: "thinking_level_change",
		id: generateId(state.byId),
		parentId: state.leafId,
		timestamp: new Date().toISOString(),
		thinkingLevel,
	};
	state._appendEntry(entry);
	return entry.id;
}

export function appendModelChangeEntry(
	state: AppendState,
	provider: string,
	modelId: string,
): string {
	const entry: ModelChangeEntry = {
		type: "model_change",
		id: generateId(state.byId),
		parentId: state.leafId,
		timestamp: new Date().toISOString(),
		provider,
		modelId,
	};
	state._appendEntry(entry);
	return entry.id;
}

export function appendCompactionEntry<T = unknown>(
	state: AppendState,
	summary: string,
	firstKeptEntryId: string,
	tokensBefore: number,
	details?: T,
	fromHook?: boolean,
): string {
	const entry: CompactionEntry<T> = {
		type: "compaction",
		id: generateId(state.byId),
		parentId: state.leafId,
		timestamp: new Date().toISOString(),
		summary,
		firstKeptEntryId,
		tokensBefore,
		details,
		fromHook,
	};
	state._appendEntry(entry);
	return entry.id;
}

export function appendCustomEntryData(
	state: AppendState,
	customType: string,
	data?: unknown,
): string {
	const entry: CustomEntry = {
		type: "custom",
		customType,
		data,
		id: generateId(state.byId),
		parentId: state.leafId,
		timestamp: new Date().toISOString(),
	};
	state._appendEntry(entry);
	return entry.id;
}

export function appendSessionInfoEntry(
	state: AppendState,
	name: string,
): string {
	const entry: SessionInfoEntry = {
		type: "session_info",
		id: generateId(state.byId),
		parentId: state.leafId,
		timestamp: new Date().toISOString(),
		name: name.trim(),
	};
	state._appendEntry(entry);
	return entry.id;
}

export function appendCustomMessageEntryData<T = unknown>(
	state: AppendState,
	customType: string,
	content: string | TextContent[],
	display: boolean,
	details?: T,
): string {
	const entry: CustomMessageEntry<T> = {
		type: "custom_message",
		customType,
		content,
		display,
		details,
		id: generateId(state.byId),
		parentId: state.leafId,
		timestamp: new Date().toISOString(),
	};
	state._appendEntry(entry);
	return entry.id;
}

export function appendLabelChangeEntry(
	state: AppendState,
	targetId: string,
	label: string | undefined,
): string {
	if (!state.byId.has(targetId)) throw new Error(`Entry ${targetId} not found`);
	const entry: LabelEntry = {
		type: "label",
		id: generateId(state.byId),
		parentId: state.leafId,
		timestamp: new Date().toISOString(),
		targetId,
		label,
	};
	state._appendEntry(entry);
	if (state.labelsById && state.labelTimestampsById) {
		if (label) {
			state.labelsById.set(targetId, label);
			state.labelTimestampsById.set(targetId, entry.timestamp);
		} else {
			state.labelsById.delete(targetId);
			state.labelTimestampsById.delete(targetId);
		}
	}
	return entry.id;
}

export function appendBranchWithSummaryEntry(
	state: AppendState & { setLeafId?: (id: string | null) => void },
	branchFromId: string | null,
	summary: string,
	details?: unknown,
	fromHook?: boolean,
): string {
	if (branchFromId !== null && !state.byId.has(branchFromId)) throw new Error(`Entry ${branchFromId} not found`);
	state.leafId = branchFromId;
	if (state.setLeafId) state.setLeafId(branchFromId);
	const entry: BranchSummaryEntry = {
		type: "branch_summary",
		id: generateId(state.byId),
		parentId: branchFromId,
		timestamp: new Date().toISOString(),
		fromId: branchFromId ?? "root",
		summary,
		details,
		fromHook,
	};
	state._appendEntry(entry);
	return entry.id;
}
