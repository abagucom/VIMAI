import type { AgentMessage } from "../plugins-tool-view/index.js";
import type { Model } from "@earendil-works/vimai-ai";
import type { SessionEntry } from "../session-storage-io/session-manager.js";
import type { FileOperations } from "../../packages/tui/src/text-utils/utils.js";

export interface BranchSummaryResult {
	summary?: string;
	readFiles?: string[];
	modifiedFiles?: string[];
	aborted?: boolean;
	error?: string;
}

/** Details stored in BranchSummaryEntry.details for file tracking */
export interface BranchSummaryDetails {
	readFiles: string[];
	modifiedFiles: string[];
}

export interface BranchPreparation {
	messages: AgentMessage[];
	fileOps: FileOperations;
	totalTokens: number;
}

export interface CollectEntriesResult {
	entries: SessionEntry[];
	commonAncestorId: string | null;
}

export interface GenerateBranchSummaryOptions {
	model: Model<any>;
	apiKey: string;
	headers?: Record<string, string>;
	signal: AbortSignal;
	customInstructions?: string;
	replaceInstructions?: boolean;
	reserveTokens?: number;
}

