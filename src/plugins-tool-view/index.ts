export * from '../plugins-events-types/types-context.js';
export * from '../plugins-events-types/types-events-session.js';
export * from '../plugins-events-types/types-events-tools.js';
export * from '../plugins-api-types/types-extension.js';
export * from '../plugins-api-types/types-tools.js';
export * from '../plugins-api-types/types-ui.js';

export type {
	AgentEvent,
	AgentMessage,
	AgentState,
	AgentTool,
	AgentToolResult,
	AgentToolUpdateCallback,
	PromptTemplate,
	Skill,
	ThinkingLevel,
	ToolExecutionMode,
} from "../../packages/agent/src/index.js";
export { uuidv7 } from "../../packages/agent/src/index.js";
export type StreamFn = any;
export type Agent = any;
export type ExtensionEvent = any;
export type CompactionResult = any;
export type CompactionPreparation = any;

export async function loadSkills(_args?: any): Promise<any> { return []; }
export async function loadPromptTemplates(_args?: any): Promise<any> { return []; }

export function shouldCompact(..._args: any[]): boolean { return false; }
export function exportSessionToHtml(..._args: any[]): any { return ""; }
export type ToolHtmlRenderer = any;
export type ExtensionErrorListener = any;
export class ExtensionRunner { [key: string]: any; constructor(..._args: any[]) {} }
export type ShutdownHandler = any;
export function wrapRegisteredTools(..._args: any[]): any { return []; }
export function createAllToolDefinitions(..._args: any[]): any { return []; }

export function calculateContextTokens(..._args: any[]): any { return 0; }
export function collectEntriesForBranchSummary(..._args: any[]): any { return []; }
export function compact(..._args: any[]): any { return Promise.resolve({}); }
export function estimateContextTokens(..._args: any[]): any { return 0; }
export function generateBranchSummary(..._args: any[]): any { return Promise.resolve(""); }
export function prepareCompaction(..._args: any[]): any { return {}; }
