import type { ResourceLoader } from "../plugins-runner-events/resource-loader.js";
import { type BuildSystemPromptOptions, buildSystemPrompt } from "../../packages/agent/src/harness-prompts/system-prompt.js";

export function normalizePromptSnippet(text: string | undefined): string | undefined {
	if (!text) return undefined;
	const oneLine = text
		.replace(/[\r\n]+/g, " ")
		.replace(/\s+/g, " ")
		.trim();
	return oneLine.length > 0 ? oneLine : undefined;
}

export function normalizePromptGuidelines(guidelines: string[] | undefined): string[] {
	if (!guidelines || guidelines.length === 0) {
		return [];
	}

	const unique = new Set<string>();
	for (const guideline of guidelines) {
		const normalized = guideline.trim();
		if (normalized.length > 0) {
			unique.add(normalized);
		}
	}
	return Array.from(unique);
}

export function rebuildSystemPrompt(
	cwd: string,
	resourceLoader: ResourceLoader,
	toolNames: string[],
	toolRegistry: Map<string, any>,
	toolPromptSnippets: Map<string, string>,
	toolPromptGuidelines: Map<string, string[]>,
): { prompt: string; options: BuildSystemPromptOptions } {
	const validToolNames = toolNames.filter((name) => toolRegistry.has(name));
	const toolSnippets: Record<string, string> = {};
	const promptGuidelines: string[] = [];
	for (const name of validToolNames) {
		const snippet = toolPromptSnippets.get(name);
		if (snippet) {
			toolSnippets[name] = snippet;
		}

		const toolGuidelines = toolPromptGuidelines.get(name);
		if (toolGuidelines) {
			promptGuidelines.push(...toolGuidelines);
		}
	}

	const loaderSystemPrompt = resourceLoader.getSystemPrompt();
	const loaderAppendSystemPrompt = resourceLoader.getAppendSystemPrompt();
	const appendSystemPrompt =
		loaderAppendSystemPrompt.length > 0 ? loaderAppendSystemPrompt.join("\n\n") : undefined;
	const loadedSkills = resourceLoader.getSkills().skills;
	const loadedContextFiles = resourceLoader.getAgentsFiles().agentsFiles;

	const options: BuildSystemPromptOptions = {
		cwd,
		skills: loadedSkills,
		contextFiles: loadedContextFiles,
		customPrompt: loaderSystemPrompt,
		appendSystemPrompt,
		selectedTools: validToolNames,
		toolSnippets,
		promptGuidelines,
	};
	return {
		prompt: buildSystemPrompt(options),
		options,
	};
}

