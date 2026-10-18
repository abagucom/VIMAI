import type {
	Agent,
	AgentTool,
	ToolDefinition,
	ToolInfo,
	ExtensionRunner,
} from "../plugins-tool-view/index.js";
import { wrapRegisteredTools } from "../plugins-tool-view/index.js";
import { createSyntheticSourceInfo } from "../system-telemetry/source-info.js";
import type { ToolDefinitionEntry } from "../session-branch-types/types.js";
import { normalizePromptGuidelines, normalizePromptSnippet } from "./system-prompt-builder.js";

export const createToolDefinitionFromAgentTool = (tool: AgentTool): ToolDefinition => ({
	name: tool.name,
	label: tool.label,
	description: tool.description,
	parameters: tool.parameters,
	prepareArguments: tool.prepareArguments,
	executionMode: tool.executionMode,
	execute: tool.execute,
});

export function installAgentToolHooks(agent: Agent, getRunner: () => ExtensionRunner): void {
	agent.beforeToolCall = async ({ toolCall, args }: any) => {
		const runner = getRunner();
		if (!runner.hasHandlers("tool_call")) {
			return undefined;
		}

		try {
			return await runner.emitToolCall({
				type: "tool_call",
				toolName: toolCall.name,
				toolCallId: toolCall.id,
				input: args as Record<string, unknown>,
			});
		} catch (err) {
			if (err instanceof Error) {
				throw err;
			}
			throw new Error(`Extension failed, blocking execution: ${String(err)}`);
		}
	};

	agent.afterToolCall = async ({ toolCall, args, result, isError }: any) => {
		const runner = getRunner();
		if (!runner.hasHandlers("tool_result")) {
			return undefined;
		}

		const hookResult = await runner.emitToolResult({
			type: "tool_result",
			toolName: toolCall.name,
			toolCallId: toolCall.id,
			input: args as Record<string, unknown>,
			content: result.content,
			details: result.details,
			isError,
		});

		if (!hookResult) {
			return undefined;
		}

		return {
			content: hookResult.content,
			details: hookResult.details,
			isError: hookResult.isError ?? isError,
		};
	};
}

export class ToolRegistryManager {
	private _toolRegistry: Map<string, AgentTool> = new Map();
	private _toolDefinitions: Map<string, ToolDefinitionEntry> = new Map();
	private _toolPromptSnippets: Map<string, string> = new Map();
	private _toolPromptGuidelines: Map<string, string[]> = new Map();

	get toolRegistry(): Map<string, AgentTool> {
		return this._toolRegistry;
	}

	get toolPromptSnippets(): Map<string, string> {
		return this._toolPromptSnippets;
	}

	get toolPromptGuidelines(): Map<string, string[]> {
		return this._toolPromptGuidelines;
	}

	getActiveToolNames(agent: Agent): string[] {
		return (agent.state.tools as any[]).map((t: any) => t.name);
	}

	getAllTools(): ToolInfo[] {
		return Array.from(this._toolDefinitions.values()).map(({ definition, sourceInfo }) => ({
			name: definition.name,
			description: definition.description,
			parameters: definition.parameters,
			sourceInfo,
		}));
	}

	getToolDefinition(name: string): ToolDefinition | undefined {
		return this._toolDefinitions.get(name)?.definition;
	}

	setActiveToolsByName(
		agent: Agent,
		toolNames: string[],
		onToolsChanged: (validToolNames: string[]) => void,
	): void {
		const tools: AgentTool[] = [];
		const validToolNames: string[] = [];
		for (const name of toolNames) {
			const tool = this._toolRegistry.get(name);
			if (tool) {
				tools.push(tool);
				validToolNames.push(name);
			}
		}
		agent.state.tools = tools;
		onToolsChanged(validToolNames);
	}

	refreshToolRegistry(
		agent: Agent,
		runner: ExtensionRunner,
		baseToolDefinitions: Map<string, ToolDefinition>,
		customTools: ToolDefinition[],
		allowedToolNames: Set<string> | undefined,
		onToolsChanged: (validToolNames: string[]) => void,
		options?: { activeToolNames?: string[]; includeAllExtensionTools?: boolean },
	): void {
		const previousRegistryNames = new Set(this._toolRegistry.keys());
		const previousActiveToolNames = this.getActiveToolNames(agent);
		const isAllowedTool = (name: string): boolean => !allowedToolNames || allowedToolNames.has(name);

		const registeredTools = runner.getAllRegisteredTools();
		const allCustomTools = [
			...registeredTools,
			...customTools.map((definition) => ({
				definition,
				sourceInfo: createSyntheticSourceInfo(`<sdk:${definition.name}>`, { source: "sdk" }),
			})),
		].filter((tool) => isAllowedTool(tool.definition.name));

		const definitionRegistry = new Map<string, ToolDefinitionEntry>(
			Array.from(baseToolDefinitions.entries())
				.filter(([name]) => isAllowedTool(name))
				.map(([name, definition]) => [
					name,
					{
						definition,
						sourceInfo: createSyntheticSourceInfo(`<builtin:${name}>`, { source: "builtin" }),
					},
				]),
		);
		for (const tool of allCustomTools) {
			definitionRegistry.set(tool.definition.name, {
				definition: tool.definition,
				sourceInfo: tool.sourceInfo,
			});
		}
		this._toolDefinitions = definitionRegistry;
		this._toolPromptSnippets = new Map(
			Array.from(definitionRegistry.values())
				.map(({ definition }) => {
					const snippet = normalizePromptSnippet(definition.promptSnippet);
					return snippet ? ([definition.name, snippet] as const) : undefined;
				})
				.filter((entry): entry is readonly [string, string] => entry !== undefined),
		);
		this._toolPromptGuidelines = new Map(
			Array.from(definitionRegistry.values())
				.map(({ definition }) => {
					const guidelines = normalizePromptGuidelines(definition.promptGuidelines);
					return guidelines.length > 0 ? ([definition.name, guidelines] as const) : undefined;
				})
				.filter((entry): entry is readonly [string, string[]] => entry !== undefined),
		);

		const wrappedExtensionTools = wrapRegisteredTools(allCustomTools, runner);
		const wrappedBuiltInTools = wrapRegisteredTools(
			Array.from(baseToolDefinitions.values())
				.filter((definition) => isAllowedTool(definition.name))
				.map((definition) => ({
					definition,
					sourceInfo: createSyntheticSourceInfo(`<builtin:${definition.name}>`, { source: "builtin" }),
				})),
			runner,
		);

		const toolRegistry = new Map<string, AgentTool>(wrappedBuiltInTools.map((tool: any) => [tool.name, tool]));
		for (const tool of wrappedExtensionTools as AgentTool[]) {
			toolRegistry.set(tool.name, tool);
		}
		this._toolRegistry = toolRegistry;

		const nextActiveToolNames = (
			options?.activeToolNames ? [...options.activeToolNames] : [...previousActiveToolNames]
		).filter((name) => isAllowedTool(name));

		if (allowedToolNames) {
			for (const toolName of this._toolRegistry.keys()) {
				if (allowedToolNames.has(toolName)) {
					nextActiveToolNames.push(toolName);
				}
			}
		} else if (options?.includeAllExtensionTools) {
			for (const tool of wrappedExtensionTools) {
				nextActiveToolNames.push(tool.name);
			}
		} else if (!options?.activeToolNames) {
			for (const toolName of this._toolRegistry.keys()) {
				if (!previousRegistryNames.has(toolName)) {
					nextActiveToolNames.push(toolName);
				}
			}
		}

		this.setActiveToolsByName(agent, [...new Set(nextActiveToolNames)], onToolsChanged);
	}
}

