import type { Theme } from "../interactive-theme-color/theme.js";
import type { ResourceDiagnostic } from "../../packages/ai/src/utils-helpers/diagnostics.js";
import type { PathMetadata } from "../plugins-manager/package-manager.js";
import { type PromptTemplate, loadPromptTemplates } from "../plugins-tool-view/index.js";
import { dedupePrompts } from "../plugins-resource-context/resource-loader-prompts.js";
import { findSourceInfoForPath, getDefaultSourceInfoForPath } from "./resource-loader-sources.js";
import { dedupeThemes, loadThemes } from "./resource-loader-themes.js";
import { type Skill, loadSkills } from "../plugins-tool-view/index.js";
import type { SourceInfo } from "../system-telemetry/source-info.js";

export function updateSkillsFromPaths(
	cwd: string,
	agentDir: string,
	noSkills: boolean,
	skillPaths: string[],
	extensionSkillSourceInfos: Map<string, SourceInfo>,
	skillsOverride?: (base: { skills: Skill[]; diagnostics: ResourceDiagnostic[] }) => { skills: Skill[]; diagnostics: ResourceDiagnostic[] },
	metadataByPath?: Map<string, PathMetadata>,
): { skills: Skill[]; diagnostics: ResourceDiagnostic[] } {
	let skillsResult: { skills: Skill[]; diagnostics: ResourceDiagnostic[] };
	if (noSkills && skillPaths.length === 0) {
		skillsResult = { skills: [], diagnostics: [] };
	} else {
		skillsResult = (loadSkills as any)({ cwd, agentDir, skillPaths, includeDefaults: false }) || { skills: [], diagnostics: [] };
	}
	const resolvedSkills = skillsOverride ? skillsOverride(skillsResult) : skillsResult;
	const skills = (resolvedSkills.skills || []).map((skill) => ({
		...skill,
		sourceInfo:
			findSourceInfoForPath(skill.filePath, agentDir, cwd, extensionSkillSourceInfos, metadataByPath) ??
			skill.sourceInfo ??
			getDefaultSourceInfoForPath(skill.filePath, agentDir, cwd),
	}));
	return { skills, diagnostics: resolvedSkills.diagnostics };
}

export function updatePromptsFromPaths(
	cwd: string,
	agentDir: string,
	noPromptTemplates: boolean,
	promptPaths: string[],
	extensionPromptSourceInfos: Map<string, SourceInfo>,
	promptsOverride?: (base: { prompts: PromptTemplate[]; diagnostics: ResourceDiagnostic[] }) => { prompts: PromptTemplate[]; diagnostics: ResourceDiagnostic[] },
	metadataByPath?: Map<string, PathMetadata>,
): { prompts: PromptTemplate[]; diagnostics: ResourceDiagnostic[] } {
	let promptsResult: { prompts: PromptTemplate[]; diagnostics: ResourceDiagnostic[] };
	if (noPromptTemplates && promptPaths.length === 0) {
		promptsResult = { prompts: [], diagnostics: [] };
	} else {
		const allPrompts = (loadPromptTemplates as any)({ cwd, agentDir, promptPaths, includeDefaults: false }) || [];
		promptsResult = dedupePrompts(allPrompts);
	}
	const resolvedPrompts = promptsOverride ? promptsOverride(promptsResult) : promptsResult;
	const prompts = resolvedPrompts.prompts.map((prompt) => ({
		...prompt,
		sourceInfo:
			findSourceInfoForPath(prompt.filePath ?? "", agentDir, cwd, extensionPromptSourceInfos, metadataByPath) ??
			prompt.sourceInfo ??
			getDefaultSourceInfoForPath(prompt.filePath ?? "", agentDir, cwd),
	}));
	return { prompts, diagnostics: resolvedPrompts.diagnostics };
}

export function updateThemesFromPaths(
	cwd: string,
	agentDir: string,
	noThemes: boolean,
	themePaths: string[],
	extensionThemeSourceInfos: Map<string, SourceInfo>,
	resolveResourcePath: (p: string) => string,
	themesOverride?: (base: { themes: Theme[]; diagnostics: ResourceDiagnostic[] }) => { themes: Theme[]; diagnostics: ResourceDiagnostic[] },
	metadataByPath?: Map<string, PathMetadata>,
): { themes: Theme[]; diagnostics: ResourceDiagnostic[] } {
	let themesResult: { themes: Theme[]; diagnostics: ResourceDiagnostic[] };
	if (noThemes && themePaths.length === 0) {
		themesResult = { themes: [], diagnostics: [] };
	} else {
		const loaded = loadThemes(agentDir, cwd, resolveResourcePath, themePaths, false);
		const deduped = dedupeThemes(loaded.themes);
		themesResult = { themes: deduped.themes, diagnostics: [...loaded.diagnostics, ...deduped.diagnostics] };
	}
	const resolvedThemes = themesOverride ? themesOverride(themesResult) : themesResult;
	const themes = resolvedThemes.themes.map((theme) => {
		const sourcePath = theme.sourcePath;
		theme.sourceInfo = sourcePath
			? (findSourceInfoForPath(sourcePath, agentDir, cwd, extensionThemeSourceInfos, metadataByPath) ??
				theme.sourceInfo ??
				getDefaultSourceInfoForPath(sourcePath, agentDir, cwd))
			: theme.sourceInfo;
		return theme;
	});
	return { themes, diagnostics: resolvedThemes.diagnostics };
}
