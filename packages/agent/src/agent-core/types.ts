export type {
	AssistantMessageEvent,
	Message,
	SimpleStreamOptions,
	ToolResultMessage,
	UserMessage,
} from "@earendil-works/vimai-ai";
import type { Static, TSchema } from "typebox";
import type {
	AssistantMessageEvent,
	Message,
	TextContent,
	ToolResultMessage,
} from "@earendil-works/vimai-ai";

import type {
	BashExecutionMessage,
	BranchSummaryMessage,
	CompactionSummaryMessage,
	CustomMessage,
} from "../harness-output-text/messages.ts";

export type {
	BashExecutionMessage,
	BranchSummaryMessage,
	CompactionSummaryMessage,
	CustomMessage,
};

export type { Static, TSchema };

export interface ToolDefinition<TParams extends TSchema = TSchema, TDetails = any, TState = any> {
	name: string;
	label?: string;
	description: string;
	parameters: TParams;
	executionMode?: "sequential" | "parallel";
	prepareArguments?: (args: any) => any;
	execute: (
		toolCallId: string,
		params: Static<TParams>,
		signal?: AbortSignal,
		onUpdate?: (update: any) => void,
		state?: TState,
	) => Promise<{ content: any[]; details?: TDetails }>;
}

export type CustomAgentMessages =
	| CustomMessage
	| BranchSummaryMessage
	| CompactionSummaryMessage
	| BashExecutionMessage;

export type AgentMessage = Message | CustomAgentMessages;

export type ThinkingLevel = "off" | "minimal" | "low" | "medium" | "high" | "xhigh";

export interface AgentContext {
	systemPrompt?: string;
	messages: AgentMessage[];
	tools: ToolDefinition[];
}

export type AgentToolResult<TDetails = any> = {
	toolCallId?: string;
	toolName?: string;
	content?: TextContent[];
	result?: any;
	details?: TDetails;
	isError?: boolean;
	terminate?: boolean;
};

export type AgentToolUpdateCallback = (update: {
	toolCallId: string;
	toolName: string;
	partialResult: any;
}) => void;

export type AgentEvent =
	| { type: "agent_start" }
	| { type: "agent_end"; messages: AgentMessage[] }
	| { type: "turn_start" }
	| { type: "turn_end"; message: AgentMessage; toolResults: ToolResultMessage[] }
	| { type: "message_start"; message: AgentMessage }
	| { type: "message_update"; message: AgentMessage; assistantMessageEvent: AssistantMessageEvent }
	| { type: "message_end"; message: AgentMessage }
	| { type: "tool_execution_start"; toolCallId: string; toolName: string; args: any }
	| { type: "tool_execution_update"; toolCallId: string; toolName: string; args: any; partialResult: any }
	| { type: "tool_execution_end"; toolCallId: string; toolName: string; result: any; isError: boolean };

export * from "../agent-loop-types/loop-types.ts";
export * from "../harness-types/types-errors.ts";
export * from "../harness-types/types-session.ts";
export * from "../harness-types/types-events.ts";
export type { AssistantMessage, Model, TextContent } from "@earendil-works/vimai-ai";
export type AgentHarnessEventResultMap = any;
export type AgentHarnessOptions<TSkill = any, TPromptTemplate = any, TTool = any> = any;
export type NavigateTreeResult = any;
export type BranchSummaryResult = any;
export type CompactionSettings = any;
