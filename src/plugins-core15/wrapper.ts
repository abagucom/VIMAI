/**
 * Tool wrappers for extension-registered tools.
 *
 * These wrappers only adapt tool execution so extension tools receive the runner context.
 * Tool call and tool result interception is handled by AgentSession via agent-core hooks.
 */

import type { AgentTool } from "@earendil-works/vimai-agent-core";
const wrapToolDefinition = (def: any, getContext: any) => ({
    name: def.name,
    description: def.description,
    parameters: def.parameters,
    execute: (args: any) => def.execute(args, getContext())
});
const wrapToolDefinitions = (defs: any[], getContext: any) => defs.map(def => wrapToolDefinition(def, getContext));
import type { ExtensionRunner } from '../plugins-core11/runner.js';
import type { RegisteredTool } from '../../packages/agent/src/agent-core/types.js';

/**
 * Wrap all registered tools into AgentTools.
 * Uses the runner's createContext() for consistent context across tools and event handlers.
 */
export function wrapRegisteredTools(registeredTools: RegisteredTool[], runner: ExtensionRunner): AgentTool[] {
	return (wrapToolDefinitions as any)(
		registeredTools.map((registeredTool) => registeredTool.definition),
		() => runner.createContext(),
	);
}
