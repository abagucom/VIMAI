import type { SimpleStreamOptions, Transport } from "@earendil-works/vimai-ai";
import { EMPTY_USAGE } from "./agent-state-helpers.ts";
import type {
	AfterToolCallContext,
	AfterToolCallResult,
	AgentContext,
	AgentEvent,
	AgentLoopConfig,
	AgentLoopTurnUpdate,
	AgentMessage,
	BeforeToolCallContext,
	BeforeToolCallResult,
	ImageContent,
	QueueMode,
	TextContent,
	ToolExecutionMode,
} from "./types.ts";

export function normalizePromptInput(
	input: string | AgentMessage | AgentMessage[],
	images?: ImageContent[],
): AgentMessage[] {
	if (Array.isArray(input)) {
		return input;
	}

	if (typeof input !== "string") {
		return [input];
	}

	const content: Array<TextContent | ImageContent> = [{ type: "text", text: input }];
	if (images && images.length > 0) {
		content.push(...images);
	}
	return [{ role: "user", content, timestamp: Date.now() }];
}

export function buildFailureMessage(
	modelApi: string,
	modelProvider: string,
	modelId: string,
	error: unknown,
	aborted: boolean,
): AgentMessage {
	return {
		role: "assistant",
		content: [{ type: "text", text: "" }],
		api: modelApi,
		provider: modelProvider,
		model: modelId,
		usage: EMPTY_USAGE,
		stopReason: aborted ? "aborted" : "error",
		errorMessage: error instanceof Error ? error.message : String(error),
		timestamp: Date.now(),
	} satisfies AgentMessage;
}

export function reduceAgentState(
	state: {
		streamingMessage?: AgentMessage;
		messages: AgentMessage[];
		pendingToolCalls: Set<string>;
		errorMessage?: string;
	},
	event: AgentEvent,
): void {
	switch (event.type) {
		case "message_start":
		case "message_update":
			state.streamingMessage = event.message;
			break;

		case "message_end":
			state.streamingMessage = undefined;
			state.messages.push(event.message);
			break;

		case "tool_execution_start": {
			const pending = new Set(state.pendingToolCalls);
			pending.add(event.toolCallId);
			state.pendingToolCalls = pending;
			break;
		}

		case "tool_execution_end": {
			const pending = new Set(state.pendingToolCalls);
			pending.delete(event.toolCallId);
			state.pendingToolCalls = pending;
			break;
		}

		case "turn_end":
			if (event.message.role === "assistant" && event.message.errorMessage) {
				state.errorMessage = event.message.errorMessage;
			}
			break;

		case "agent_end":
			state.streamingMessage = undefined;
			break;
	}
}
