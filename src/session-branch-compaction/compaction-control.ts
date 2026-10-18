import type { AssistantMessage } from "@earendil-works/vimai-ai";
import type {
	Agent,
	ExtensionRunner,
	ThinkingLevel,
	CompactionResult,
} from "../plugins-tool-view/index.js";
import type { SessionManager } from "../session-storage-io/session-manager.js";
import type { SettingsManager } from "../system-settings/settings-manager.js";
import type { ModelRegistry } from "../ai-models-registry/model-registry.js";
import { runManualCompaction } from "./manual-compaction.js";
import { checkCompaction, executeAutoCompaction } from "./auto-compaction.js";

export interface CompactionControllerContext {
	agent: Agent;
	sessionManager: SessionManager;
	settingsManager: SettingsManager;
	modelRegistry: ModelRegistry;
	extensionRunner: ExtensionRunner;
	thinkingLevel: ThinkingLevel;
	abort: () => Promise<void>;
	emit: (event: any) => void;
	disconnectFromAgent: () => void;
	reconnectToAgent: () => void;
}

export class CompactionController {
	private _compactionAbortController: AbortController | undefined = undefined;
	private _autoCompactionAbortController: AbortController | undefined = undefined;
	private _branchSummaryAbortController: AbortController | undefined = undefined;
	private _overflowRecoveryAttempted = { value: false };

	get isCompacting(): boolean {
		return (
			this._autoCompactionAbortController !== undefined ||
			this._compactionAbortController !== undefined ||
			this._branchSummaryAbortController !== undefined
		);
	}

	setBranchSummaryAbortController(controller: AbortController | undefined): void {
		this._branchSummaryAbortController = controller;
	}

	resetOverflowRecovery(): void {
		this._overflowRecoveryAttempted.value = false;
	}

	abortCompaction(): void {
		this._compactionAbortController?.abort();
		this._autoCompactionAbortController?.abort();
	}

	abortBranchSummary(): void {
		this._branchSummaryAbortController?.abort();
	}

	async compact(
		ctx: CompactionControllerContext,
		customInstructions?: string,
	): Promise<CompactionResult> {
		ctx.disconnectFromAgent();
		await ctx.abort();
		this._compactionAbortController = new AbortController();
		ctx.emit({ type: "compaction_start", reason: "manual" });

		{
			const compactionResult = await runManualCompaction(ctx, this._compactionAbortController, customInstructions);
			ctx.emit({
				type: "compaction_end",
				reason: "manual",
				result: compactionResult,
				aborted: false,
				willRetry: false,
			});
			return compactionResult;
		}
{
			this._compactionAbortController = undefined;
			ctx.reconnectToAgent();
		}
	}

	async checkCompaction(
		ctx: CompactionControllerContext,
		assistantMessage: AssistantMessage,
		skipAbortedCheck = true,
	): Promise<boolean> {
		return checkCompaction(
			ctx,
			assistantMessage,
			this._overflowRecoveryAttempted,
			(reason, willRetry) => this.runAutoCompaction(ctx, reason, willRetry),
			skipAbortedCheck,
		);
	}

	async runAutoCompaction(
		ctx: CompactionControllerContext,
		reason: "overflow" | "threshold",
		willRetry: boolean,
	): Promise<boolean> {
		this._autoCompactionAbortController = new AbortController();
		{
			return await executeAutoCompaction(ctx, reason, willRetry, this._autoCompactionAbortController);
		}
{
			this._autoCompactionAbortController = undefined;
		}
	}
}

