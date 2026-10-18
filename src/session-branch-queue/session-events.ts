import type { AgentEvent, ExtensionRunner } from "../plugins-tool-view/index.js";
import type { AssistantMessage } from "@earendil-works/vimai-ai";
import type { SessionManager } from "../session-storage-io/session-manager.js";
import type { SettingsManager } from "../system-settings/settings-manager.js";
import type { PromptQueue } from "./prompt-queue.js";
import type { RetryController } from "../session-branch-execution/retry-control.js";
import { willRetryAfterAgentEnd } from "../session-branch-execution/retry-control.js";
import type { CompactionController } from "../session-branch-compaction/compaction-control.js";
import { getUserMessageText } from "./skill-executor.js";

export interface SessionEventsContext {
	sessionManager: SessionManager;
	settingsManager: SettingsManager;
	extensionRunner: ExtensionRunner;
	queue: PromptQueue;
	retry: RetryController;
	compaction: CompactionController;
	turnIndexRef: { current: number };
	lastAssistantMessageRef: { current?: AssistantMessage };
	emit: (event: any) => void;
	emitQueueUpdate: () => void;
	getModel: () => any;
}

export async function emitExtensionEvent(
	runner: ExtensionRunner,
	event: AgentEvent,
	turnIndexRef: { current: number },
): Promise<void> {
	if (event.type === "agent_start") {
		turnIndexRef.current = 0;
		await runner.emit({ type: "agent_start" });
	} else if (event.type === "agent_end") {
		await runner.emit({ type: "agent_end", messages: event.messages });
	} else if (event.type === "turn_start") {
		await runner.emit({ type: "turn_start", turnIndex: turnIndexRef.current, timestamp: Date.now() });
	} else if (event.type === "turn_end") {
		await runner.emit({ type: "turn_end", turnIndex: turnIndexRef.current, message: event.message, toolResults: event.toolResults });
		turnIndexRef.current++;
	} else if (event.type === "message_start") {
		await runner.emit({ type: "message_start", message: event.message });
	} else if (event.type === "message_update") {
		await runner.emit({ type: "message_update", message: event.message, assistantMessageEvent: event.assistantMessageEvent });
	} else if (event.type === "message_end") {
		const rep = await runner.emitMessageEnd({ type: "message_end", message: event.message });
		if (rep && rep !== event.message) {
			const tr = event.message as any;
			for (const k of Object.keys(tr)) delete tr[k];
			Object.assign(tr, rep);
		}
	} else if (event.type === "tool_execution_start") {
		await runner.emit({ type: "tool_execution_start", toolName: event.toolName || "", toolCallId: event.toolCallId, args: event.args });
	} else if (event.type === "tool_execution_update") {
		await runner.emit({ type: "tool_execution_update", toolName: event.toolName || "", toolCallId: event.toolCallId, args: event.args, partialResult: event.partialResult });
	} else if (event.type === "tool_execution_end") {
		await runner.emit({ type: "tool_execution_end", toolCallId: event.toolCallId, result: event.result, isError: event.isError });
	}
}

export async function handleSessionAgentEvent(
	ctx: SessionEventsContext,
	event: AgentEvent,
): Promise<void> {
	if (event.type === "message_start" && event.message.role === "user") {
		ctx.compaction.resetOverflowRecovery();
		ctx.queue.handleUserMessageStart(getUserMessageText(event.message), ctx.emitQueueUpdate);
	}

	await emitExtensionEvent(ctx.extensionRunner, event, ctx.turnIndexRef);
	ctx.emit(
		event.type === "agent_end"
			? { ...event, willRetry: willRetryAfterAgentEnd(event, ctx.retry.retryAttempt, ctx.settingsManager, ctx.getModel()) }
			: event,
	);

	if (event.type === "message_end") {
		if (event.message.role === "custom") {
			ctx.sessionManager.appendCustomMessageEntry(
				event.message.customType,
				event.message.content,
				event.message.display,
				event.message.details,
			);
		} else if (event.message.role === "user" || event.message.role === "assistant" || event.message.role === "toolResult") {
			ctx.sessionManager.appendMessage(event.message);
		}
		if (event.message.role === "assistant") {
			ctx.lastAssistantMessageRef.current = event.message;
			const assistantMsg = event.message as AssistantMessage;
			if (assistantMsg.stopReason !== "error") {
				ctx.compaction.resetOverflowRecovery();
			}
			if (assistantMsg.stopReason !== "error" && ctx.retry.retryAttempt > 0) {
				ctx.emit({ type: "auto_retry_end", success: true, attempt: ctx.retry.retryAttempt });
				ctx.retry.resetAttempt();
			}
		}
	}
}

