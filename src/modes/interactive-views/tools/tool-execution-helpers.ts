import type { ToolDefinition } from "../../../../packages/agent/src/agent-core/types.js";
import { createAllToolDefinitions, type ToolName } from "../../../../packages/agent/src/index.js";

export interface ToolExecutionOptions {
	showImages?: boolean;
	imageWidthCells?: number;
}

export interface ToolExecutionResult {
	content: Array<{ type: string; text?: string; data?: string; mimeType?: string }>;
	isError: boolean;
	details?: any;
}

export function resolveBuiltInToolDefinition(toolName: string, cwd: string): ToolDefinition<any, any> | undefined {
	try {
		const allBuiltIns = createAllToolDefinitions(cwd);
		return allBuiltIns[toolName as ToolName];
	} catch {
		return undefined;
	}
}

export function getCallRenderer(
	toolDef?: ToolDefinition<any, any>,
	builtInDef?: ToolDefinition<any, any>,
): ToolDefinition<any, any>["renderCall"] | undefined {
	if (!builtInDef) return toolDef?.renderCall;
	if (!toolDef) return builtInDef.renderCall;
	return toolDef.renderCall ?? builtInDef.renderCall;
}

export function getResultRenderer(
	toolDef?: ToolDefinition<any, any>,
	builtInDef?: ToolDefinition<any, any>,
): ToolDefinition<any, any>["renderResult"] | undefined {
	if (!builtInDef) return toolDef?.renderResult;
	if (!toolDef) return builtInDef.renderResult;
	return toolDef.renderResult ?? builtInDef.renderResult;
}

export function getRenderShell(
	toolDef?: ToolDefinition<any, any>,
	builtInDef?: ToolDefinition<any, any>,
): "default" | "self" {
	if (!builtInDef) return toolDef?.renderShell ?? "default";
	if (!toolDef) return builtInDef.renderShell ?? "default";
	return toolDef.renderShell ?? builtInDef.renderShell ?? "default";
}
