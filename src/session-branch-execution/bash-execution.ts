import type { Agent } from "../plugins-tool-view/index.js";
import type { SessionManager } from "../session-storage-io/session-manager.js";
import type { SettingsManager } from "../system-settings/settings-manager.js";
import { type BashResult, executeBashWithOperations } from "../system-core/bash-executor.js";
import { createLocalBashOperations } from "../plugins-core/bash-operations.js";
import type { BashExecutionMessage } from "../../packages/agent/src/harness-output-text/messages.js";

type BashOperations = any;

export class BashExecutionManager {
	private _bashAbortController: AbortController | undefined = undefined;
	private _pendingBashMessages: BashExecutionMessage[] = [];

	get isBashRunning(): boolean {
		return this._bashAbortController !== undefined;
	}

	get hasPendingBashMessages(): boolean {
		return this._pendingBashMessages.length > 0;
	}

	abortBash(): void {
		this._bashAbortController?.abort();
	}

	recordBashResult(
		agent: Agent,
		sessionManager: SessionManager,
		command: string,
		result: BashResult,
		options?: { excludeFromContext?: boolean },
	): void {
		const bashMessage: BashExecutionMessage = {
			role: "bashExecution",
			command,
			output: (result as any).output,
			exitCode: (result as any).exitCode,
			cancelled: (result as any).cancelled,
			truncated: (result as any).truncated,
			fullOutputPath: (result as any).fullOutputPath,
			timestamp: Date.now(),
			excludeFromContext: options?.excludeFromContext,
		};

		if (agent.state.isStreaming) {
			this._pendingBashMessages.push(bashMessage);
		} else {
			agent.state.messages.push(bashMessage);
			sessionManager.appendMessage(bashMessage);
		}
	}

	flushPendingBashMessages(agent: Agent, sessionManager: SessionManager): void {
		if (this._pendingBashMessages.length === 0) return;

		for (const bashMessage of this._pendingBashMessages) {
			agent.state.messages.push(bashMessage);
			sessionManager.appendMessage(bashMessage);
		}
		this._pendingBashMessages = [];
	}

	async executeBash(
		agent: Agent,
		sessionManager: SessionManager,
		settingsManager: SettingsManager,
		command: string,
		onChunk?: (chunk: string) => void,
		options?: { excludeFromContext?: boolean; operations?: BashOperations },
	): Promise<BashResult> {
		this._bashAbortController = new AbortController();

		const prefix = settingsManager.getShellCommandPrefix();
		const shellPath = settingsManager.getShellPath();
		const resolvedCommand = prefix ? `${prefix}\n${command}` : command;

		try {
			const result = await ((executeBashWithOperations as any) || (async () => ({})))(
				resolvedCommand,
				sessionManager.getCwd(),
				options?.operations ?? ((createLocalBashOperations as any) || (() => ({})))({ shellPath }),
				{
					onChunk,
					signal: this._bashAbortController.signal,
				},
			);

			this.recordBashResult(agent, sessionManager, command, result, options);
			return result;
		} finally {
			this._bashAbortController = undefined;
		}
	}
}

