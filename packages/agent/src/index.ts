// Core Agent
export * from "./agent-core/agent.ts";
export * from "./agent-core/types.ts";

// Loop functions
export * from "./agent-loop/agent-loop.ts";

// Harness
export * from "./harness-output-text/agent-harness.ts";
export * from "./harness-output-stream/agent-harness-events.ts";
export * from "./harness-output-stream/agent-harness-tree.ts";
export * from "./harness-output-stream/agent-harness-loop.ts";
export * from "./harness-output-stream/harness-shell-output.ts";

// Compaction
export {
	type BranchPreparation,
	type BranchSummaryDetails,
	type CollectEntriesResult,
	collectEntriesForBranchSummary,
	generateBranchSummary,
	prepareBranchEntries,
} from "./harness-compaction/branch-summarization.ts";
export {
	compact,
	DEFAULT_COMPACTION_SETTINGS,
	prepareCompaction,
	type CompactionResult,
} from "./harness-compaction-utils/compaction.ts";
export {
	generateSummary,
} from "./harness-compaction-utils/compaction-summarizer.ts";
export {
	calculateContextTokens,
	estimateContextTokens,
	estimateTokens,
	findCutPoint,
	findTurnStartIndex,
	getLastAssistantUsage,
	shouldCompact,
} from "./harness-compaction/compaction-cutpoint.ts";

// Messages & Storage
export * from "./harness-output-text/messages.ts";
export * from "./harness-prompts/prompt-templates.ts";
export * from "./harness-session-storage/session-jsonl-repo.ts";
export * from "./harness-session-storage/session-memory-repo.ts";
export * from "./harness-session-repo/session-repo-utils.ts";
export { Session as SessionImpl, buildSessionContext } from "./harness-session-repo/session.ts";
export { uuidv7 } from "./harness-session-repo/session-uuid.ts";
export * from "./harness-prompts/skills.ts";
export * from "./harness-prompts/skills-utils.js";
export type { Message } from "@earendil-works/vimai-ai";

// Truncate & Proxy
export * from "./harness-truncate/harness-truncate.ts";
export * from "./proxy/proxy.ts";
