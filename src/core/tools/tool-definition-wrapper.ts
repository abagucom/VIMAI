import type { AgentTool } from "@earendil-works/pi-agent-core";
import type { ToolDefinition } from "../extensions/types.js";

export function createToolDefinitionFromAgentTool(tool: AgentTool): ToolDefinition {
    return {
        name: tool.name,
        description: tool.description,
        parameters: tool.parameters,
        execute: tool.execute,
    } as any;
}
