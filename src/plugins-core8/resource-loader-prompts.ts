import { existsSync } from "node:fs";
import { join } from "node:path";
import { CONFIG_DIR_NAME } from "../app/app-entry/config.js";
import type { ResourceDiagnostic } from "../../packages/ai/src/utils-helpers/diagnostics.js";
import type { PromptTemplate } from "../../packages/agent/src/harness-prompts/prompt-templates.js";

export function dedupePrompts(prompts: PromptTemplate[]): { prompts: PromptTemplate[]; diagnostics: ResourceDiagnostic[] } {
	const seen = new Map<string, PromptTemplate>();
	const diagnostics: ResourceDiagnostic[] = [];
	for (const prompt of prompts) {
		const existing = seen.get(prompt.name);
		if (existing) {
			diagnostics.push({
				type: "collision",
				message: `name "/${prompt.name}" collision`,
				path: prompt.filePath,
				collision: {
					resourceType: "prompt",
					name: prompt.name,
					winnerPath: existing.filePath,
					loserPath: prompt.filePath,
				},
			});
		} else {
			seen.set(prompt.name, prompt);
		}
	}
	return { prompts: Array.from(seen.values()), diagnostics };
}

export function discoverSystemPromptFile(cwd: string, agentDir: string): string | undefined {
	const projectPath = join(cwd, CONFIG_DIR_NAME, "SYSTEM.md");
	if (existsSync(projectPath)) return projectPath;
	const globalPath = join(agentDir, "SYSTEM.md");
	if (existsSync(globalPath)) return globalPath;
	return undefined;
}

export function discoverAppendSystemPromptFile(cwd: string, agentDir: string): string | undefined {
	const projectPath = join(cwd, CONFIG_DIR_NAME, "APPEND_SYSTEM.md");
	if (existsSync(projectPath)) return projectPath;
	const globalPath = join(agentDir, "APPEND_SYSTEM.md");
	if (existsSync(globalPath)) return globalPath;
	return undefined;
}
