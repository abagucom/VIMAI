import type { AgentMessage } from "@earendil-works/vimai-agent-core";
import type { ImageContent, TextContent } from "@earendil-works/vimai-ai";
import type { BashResult } from "../../bash-executor.js";
import type { CustomMessage } from "../../messages.js";

export interface UserBashEvent {
	type: "user_bash";
	input: any;
}

export type InputSource = "interactive" | "rpc" | "extension";

export interface InputEvent {
	type: "input";
	text: string;
	images?: ImageContent[];
	source: InputSource;
}

export type InputEventResult =
	| { action: "continue" }
	| { action: "transform"; text: string; images?: ImageContent[] }
	| { action: "handled" };

interface ToolCallEventBase {
	type: "tool_call";
	toolCallId: string;
}

export interface BashToolCallEvent extends ToolCallEventBase {
	toolName: "bash";
	input: any;
}

export interface ReadToolCallEvent extends ToolCallEventBase {
	toolName: "read";
	input: any;
}

export interface EditToolCallEvent extends ToolCallEventBase {
	toolName: "edit";
	input: any;
}

export interface WriteToolCallEvent extends ToolCallEventBase {
	toolName: "write";
	input: any;
}

export interface GrepToolCallEvent extends ToolCallEventBase {
	toolName: "grep";
	input: any;
}

export interface FindToolCallEvent extends ToolCallEventBase {
	toolName: "find";
	input: any;
}

export interface LsToolCallEvent extends ToolCallEventBase {
	toolName: "ls";
	input: any;
}

export interface CustomToolCallEvent extends ToolCallEventBase {
	toolName: string;
	input: Record<string, unknown>;
}

export type ToolCallEvent =
	| BashToolCallEvent
	| ReadToolCallEvent
	| EditToolCallEvent
	| WriteToolCallEvent
	| GrepToolCallEvent
	| FindToolCallEvent
	| LsToolCallEvent
	| CustomToolCallEvent;

interface ToolResultEventBase {
	type: "tool_result";
	toolCallId: string;
	input: Record<string, unknown>;
	content: (TextContent | ImageContent)[];
	isError: boolean;
}

export interface BashToolResultEvent extends ToolResultEventBase {
	toolName: "bash";
	details: any | undefined;
}

export interface ReadToolResultEvent extends ToolResultEventBase {
	toolName: "read";
	details: any | undefined;
}

export interface EditToolResultEvent extends ToolResultEventBase {
	toolName: "edit";
	details: any | undefined;
}

export interface WriteToolResultEvent extends ToolResultEventBase {
	toolName: "write";
	details: undefined;
}

export interface GrepToolResultEvent extends ToolResultEventBase {
	toolName: "grep";
	details: any | undefined;
}

export interface FindToolResultEvent extends ToolResultEventBase {
	toolName: "find";
	details: any | undefined;
}

export interface LsToolResultEvent extends ToolResultEventBase {
	toolName: "ls";
	details: any | undefined;
}

export interface CustomToolResultEvent extends ToolResultEventBase {
	toolName: string;
	details: unknown;
}

export type ToolResultEvent =
	| BashToolResultEvent
	| ReadToolResultEvent
	| EditToolResultEvent
	| WriteToolResultEvent
	| GrepToolResultEvent
	| FindToolResultEvent
	| LsToolResultEvent
	| CustomToolResultEvent;

export function isBashToolResult(e: ToolResultEvent): e is BashToolResultEvent { return e.toolName === "bash"; }
export function isReadToolResult(e: ToolResultEvent): e is ReadToolResultEvent { return e.toolName === "read"; }
export function isEditToolResult(e: ToolResultEvent): e is EditToolResultEvent { return e.toolName === "edit"; }
export function isWriteToolResult(e: ToolResultEvent): e is WriteToolResultEvent { return e.toolName === "write"; }
export function isGrepToolResult(e: ToolResultEvent): e is GrepToolResultEvent { return e.toolName === "grep"; }
export function isFindToolResult(e: ToolResultEvent): e is FindToolResultEvent { return e.toolName === "find"; }
export function isLsToolResult(e: ToolResultEvent): e is LsToolResultEvent { return e.toolName === "ls"; }

export function isToolCallEventType(toolName: "bash", event: ToolCallEvent): event is BashToolCallEvent;
export function isToolCallEventType(toolName: "read", event: ToolCallEvent): event is ReadToolCallEvent;
export function isToolCallEventType(toolName: "edit", event: ToolCallEvent): event is EditToolCallEvent;
export function isToolCallEventType(toolName: "write", event: ToolCallEvent): event is WriteToolCallEvent;
export function isToolCallEventType(toolName: "grep", event: ToolCallEvent): event is GrepToolCallEvent;
export function isToolCallEventType(toolName: "find", event: ToolCallEvent): event is FindToolCallEvent;
export function isToolCallEventType(toolName: "ls", event: ToolCallEvent): event is LsToolCallEvent;
export function isToolCallEventType<TName extends string, TInput extends Record<string, unknown>>(
	toolName: TName,
	event: ToolCallEvent,
): event is ToolCallEvent & { toolName: TName; input: TInput };
export function isToolCallEventType(toolName: string, event: ToolCallEvent): boolean {
	return event.toolName === toolName;
}

export interface ContextEventResult { messages?: AgentMessage[]; }
export type BeforeProviderRequestEventResult = unknown;
export interface ToolCallEventResult { block?: boolean; reason?: string; }
export interface UserBashEventResult { operations?: any; result?: BashResult; }
export interface ToolResultEventResult { content?: (TextContent | ImageContent)[]; details?: unknown; isError?: boolean; }
export interface MessageEndEventResult { message?: AgentMessage; }
export interface BeforeAgentStartEventResult {
	message?: Pick<CustomMessage, "customType" | "content" | "display" | "details">;
	systemPrompt?: string;
}

export interface SessionBeforeSwitchResult { cancel?: boolean; }
export interface SessionBeforeForkResult { cancel?: boolean; skipConversationRestore?: boolean; }
export interface SessionBeforeCompactResult { cancel?: boolean; compaction?: any; }
export interface SessionBeforeTreeResult {
	cancel?: boolean;
	summary?: { summary: string; details?: unknown };
	customInstructions?: string;
	replaceInstructions?: boolean;
	label?: string;
}
