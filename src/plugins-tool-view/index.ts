export * from '../plugins-events-types/types-context.js';
export * from '../plugins-events-types/types-events-session.js';
export * from '../plugins-events-types/types-events-tools.js';
export * from '../plugins-api-types/types-extension.js';
export * from '../plugins-api-types/types-tools.js';
export * from '../plugins-api-types/types-ui.js';

export type AgentEvent = any;
export type AgentMessage = any;
export type AgentState = any;
export interface AgentTool<TParameters = any, TDetails = any> {
	name: string;
	label?: string;
	description: string;
	parameters: TParameters;
	prepareArguments?: (raw: any) => any;
	executionMode?: ToolExecutionMode;
	execute: (
		toolCallId: string,
		params: any,
		signal?: AbortSignal,
		onUpdate?: AgentToolUpdateCallback,
	) => Promise<AgentToolResult<TDetails>>;
}
export type AgentToolResult<TDetails = any> = {
	content: Array<{ type: string; [key: string]: any }>;
	details?: TDetails;
};
export type AgentToolUpdateCallback = (update: any) => void;
export interface PromptTemplate {
	name: string;
	description?: string;
	template?: string;
	filePath?: string;
	[key: string]: any;
}
export interface Skill {
	name: string;
	description: string;
	filePath: string;
	disableModelInvocation?: boolean;
	[key: string]: any;
}
export type ThinkingLevel = "minimal" | "low" | "medium" | "high" | "xhigh" | "off";
export type ToolExecutionMode = any;

export function uuidv7(): string {
	return "00000000-0000-7000-0000-000000000000";
}

export type StreamFn = any;
export type Agent = any;
export type ExtensionEvent = any;
export type CompactionResult = any;
export type CompactionPreparation = any;

export async function loadSkills(args?: any): Promise<Skill[]> { return []; }
export async function loadPromptTemplates(args?: any): Promise<PromptTemplate[]> { return []; }

export function shouldCompact(tokens: number, contextWindow: number, settings: any): boolean { return false; }
export function exportSessionToHtml(session: any): string { return ""; }
export type ToolHtmlRenderer = any;
export type ExtensionErrorListener = any;
export class ExtensionRunner {
	[key: string]: any;
	constructor(args?: any) {}
}
export type ShutdownHandler = any;
export function wrapRegisteredTools(tools: any[]): any[] { return []; }
export function createAllToolDefinitions(tools: any[]): any[] { return []; }

export function calculateContextTokens(usage: any): number { return 0; }
export function collectEntriesForBranchSummary(entries: any[]): any[] { return []; }
export function compact(options: any): Promise<any> { return Promise.resolve({}); }
export function estimateContextTokens(messages: any[]): any { return 0; }
export function generateBranchSummary(options: any): Promise<string> { return Promise.resolve(""); }
export function prepareCompaction(options: any): any { return {}; }
