import { join } from "node:path";
import type { AssistantMessage } from "@earendil-works/vimai-ai";
import { createSessionId, generateId } from "../session-storage-io/session-manager-migration.js";
import {
	CURRENT_SESSION_VERSION,
	type FileEntry,
	type LabelEntry,
	type SessionEntry,
	type SessionHeader,
} from "../session-storage-io/session-manager-types.js";

export interface BranchState {
	sessionFile: string | undefined;
	sessionDir: string;
	cwd: string;
	persist: boolean;
	flushed: boolean;
	fileEntries: FileEntry[];
	sessionId: string;
	labelsById: Map<string, string>;
	labelTimestampsById: Map<string, string>;
	getBranch: (leafId: string) => SessionEntry[];
	getSessionDir: () => string;
	_buildIndex: () => void;
	_rewriteFile: () => void;
}

export function createBranchedSessionImpl(
	state: BranchState,
	leafId: string,
): string | undefined {
	const previousSessionFile = state.sessionFile;
	const path = state.getBranch(leafId);
	if (path.length === 0) throw new Error(`Entry ${leafId} not found`);

	const pathWithoutLabels = path.filter((e) => e.type !== "label");
	const newSessionId = createSessionId();
	const timestamp = new Date().toISOString();
	const fileTimestamp = timestamp.replace(/[:.]/g, "-");
	const newSessionFile = join(state.getSessionDir(), `${fileTimestamp}_${newSessionId}.jsonl`);

	const header: SessionHeader = {
		type: "session",
		version: CURRENT_SESSION_VERSION,
		id: newSessionId,
		timestamp,
		cwd: state.cwd,
		parentSession: state.persist ? previousSessionFile : undefined,
	};

	const pathEntryIds = new Set(pathWithoutLabels.map((e) => e.id));
	const labelsToWrite: Array<{ targetId: string; label: string; timestamp: string }> = [];
	for (const [targetId, label] of state.labelsById) {
		if (pathEntryIds.has(targetId)) {
			labelsToWrite.push({ targetId, label, timestamp: state.labelTimestampsById.get(targetId)! });
		}
	}

	if (state.persist) {
		const lastEntryId = pathWithoutLabels[pathWithoutLabels.length - 1]?.id || null;
		let parentId = lastEntryId;
		const labelEntries: LabelEntry[] = [];
		for (const { targetId, label, timestamp: labelTimestamp } of labelsToWrite) {
			const labelEntry: LabelEntry = {
				type: "label",
				id: generateId(new Set(pathEntryIds)),
				parentId,
				timestamp: labelTimestamp,
				targetId,
				label,
			};
			pathEntryIds.add(labelEntry.id);
			labelEntries.push(labelEntry);
			parentId = labelEntry.id;
		}

		state.fileEntries = [header, ...pathWithoutLabels, ...labelEntries];
		state.sessionId = newSessionId;
		state.sessionFile = newSessionFile;
		state._buildIndex();

		const hasAssistant = state.fileEntries.some((e) => e.type === "message" && (e.message as AssistantMessage).role === "assistant");
		if (hasAssistant) {
			state._rewriteFile();
			state.flushed = true;
		} else {
			state.flushed = false;
		}

		return newSessionFile;
	}

	const labelEntries: LabelEntry[] = [];
	let parentId = pathWithoutLabels[pathWithoutLabels.length - 1]?.id || null;
	for (const { targetId, label, timestamp: labelTimestamp } of labelsToWrite) {
		const labelEntry: LabelEntry = {
			type: "label",
			id: generateId(new Set([...pathEntryIds, ...labelEntries.map((e) => e.id)])),
			parentId,
			timestamp: labelTimestamp,
			targetId,
			label,
		};
		labelEntries.push(labelEntry);
		parentId = labelEntry.id;
	}
	state.fileEntries = [header, ...pathWithoutLabels, ...labelEntries];
	state.sessionId = newSessionId;
	state._buildIndex();
	return undefined;
}
