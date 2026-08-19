import { existsSync, statSync } from "node:fs";
import { join } from "node:path";
import type { Theme } from '../interactive-theme-color/theme.js';
import { isLocalPath, resolvePath } from '../utils/fs/paths.ts';
import { createEventBus, type EventBus } from '../system-events/event-bus.js';
import { createExtensionRuntime, loadExtensions } from '../../packages/tui/src/widget-components/loader.js';
import type { ExtensionFactory, LoadExtensionsResult } from "../plugins-tool-view/index.js";
import { PackageManager as DefaultPackageManager, type PathMetadata } from '../plugins-manager/package-manager.js';
import type { PromptTemplate, Skill } from "../plugins-tool-view/index.js";
import { loadExtensionFactories, mergePaths, normalizeExtensionPaths, resolveResourcePath } from '../plugins-resource-context/resource-loader-extensions.js';
import { discoverAppendSystemPromptFile, discoverSystemPromptFile } from '../plugins-resource-context/resource-loader-prompts.js';
import { loadProjectContextFiles, resolvePromptInput } from '../plugins-resource-context/resource-loader-context.js';
import { applyExtensionSourceInfo, detectExtensionConflicts } from '../plugins-resource-themes/resource-loader-sources.js';
import type { DefaultResourceLoaderOptions, ResourceExtensionPaths, ResourceLoader } from '../plugins-resource-themes/resource-loader-types.js';
import { updatePromptsFromPaths, updateSkillsFromPaths, updateThemesFromPaths } from '../plugins-resource-themes/resource-loader-updaters.js';
import { SettingsManager } from '../system-settings/settings-manager.js';

import { createSourceInfo, type SourceInfo } from '../system-telemetry/source-info.js';
import type { ResourceDiagnostic } from '../../packages/ai/src/utils-helpers/diagnostics.js';

export * from '../plugins-resource-themes/resource-loader-types.js';
export * from '../plugins-resource-context/resource-loader-context.js';

export class DefaultResourceLoader implements ResourceLoader {
	private cwd: string;
	private agentDir: string;
	private settingsManager: SettingsManager;
	private eventBus: EventBus;
	private packageManager: DefaultPackageManager;
	private additionalExtensionPaths: string[];
	private additionalSkillPaths: string[];
	private additionalPromptTemplatePaths: string[];
	private additionalThemePaths: string[];
	private extensionFactories: ExtensionFactory[];
	private noExtensions: boolean;
	private noSkills: boolean;
	private noPromptTemplates: boolean;
	private noThemes: boolean;
	private noContextFiles: boolean;
	private systemPromptSource?: string;
	private appendSystemPromptSource?: string[];
	private extensionsOverride?: (base: LoadExtensionsResult) => LoadExtensionsResult;
	private skillsOverride?: (base: { skills: Skill[]; diagnostics: ResourceDiagnostic[] }) => { skills: Skill[]; diagnostics: ResourceDiagnostic[] };
	private promptsOverride?: (base: { prompts: PromptTemplate[]; diagnostics: ResourceDiagnostic[] }) => { prompts: PromptTemplate[]; diagnostics: ResourceDiagnostic[] };
	private themesOverride?: (base: { themes: Theme[]; diagnostics: ResourceDiagnostic[] }) => { themes: Theme[]; diagnostics: ResourceDiagnostic[] };
	private agentsFilesOverride?: (base: { agentsFiles: Array<{ path: string; content: string }> }) => { agentsFiles: Array<{ path: string; content: string }> };
	private systemPromptOverride?: (base: string | undefined) => string | undefined;
	private appendSystemPromptOverride?: (base: string[]) => string[];

	private extensionsResult: LoadExtensionsResult;
	private skills: Skill[] = [];
	private skillDiagnostics: ResourceDiagnostic[] = [];
	private prompts: PromptTemplate[] = [];
	private promptDiagnostics: ResourceDiagnostic[] = [];
	private themes: Theme[] = [];
	private themeDiagnostics: ResourceDiagnostic[] = [];
	private agentsFiles: Array<{ path: string; content: string }> = [];
	private systemPrompt?: string;
	private appendSystemPrompt: string[] = [];
	private lastSkillPaths: string[] = [];
	private extensionSkillSourceInfos = new Map<string, SourceInfo>();
	private extensionPromptSourceInfos = new Map<string, SourceInfo>();
	private extensionThemeSourceInfos = new Map<string, SourceInfo>();
	private lastPromptPaths: string[] = [];
	private lastThemePaths: string[] = [];

	constructor(options: DefaultResourceLoaderOptions) {
		this.cwd = resolvePath(options.cwd);
		this.agentDir = resolvePath(options.agentDir);
		this.settingsManager = options.settingsManager ?? SettingsManager.create(this.cwd, this.agentDir);
		this.eventBus = options.eventBus ?? createEventBus();
		this.packageManager = new DefaultPackageManager({ cwd: this.cwd, agentDir: this.agentDir, settingsManager: this.settingsManager });
		this.additionalExtensionPaths = options.additionalExtensionPaths ?? [];
		this.additionalSkillPaths = options.additionalSkillPaths ?? [];
		this.additionalPromptTemplatePaths = options.additionalPromptTemplatePaths ?? [];
		this.additionalThemePaths = options.additionalThemePaths ?? [];
		this.extensionFactories = options.extensionFactories ?? [];
		this.noExtensions = options.noExtensions ?? false;
		this.noSkills = options.noSkills ?? false;
		this.noPromptTemplates = options.noPromptTemplates ?? false;
		this.noThemes = options.noThemes ?? false;
		this.noContextFiles = options.noContextFiles ?? false;
		this.systemPromptSource = options.systemPrompt;
		this.appendSystemPromptSource = options.appendSystemPrompt;
		this.extensionsOverride = options.extensionsOverride;
		this.skillsOverride = options.skillsOverride;
		this.promptsOverride = options.promptsOverride;
		this.themesOverride = options.themesOverride;
		this.agentsFilesOverride = options.agentsFilesOverride;
		this.systemPromptOverride = options.systemPromptOverride;
		this.appendSystemPromptOverride = options.appendSystemPromptOverride;
		this.extensionsResult = { extensions: [], errors: [], runtime: createExtensionRuntime() };
	}

	getExtensions(): LoadExtensionsResult { return this.extensionsResult; }
	getSkills(): { skills: Skill[]; diagnostics: ResourceDiagnostic[] } { return { skills: this.skills, diagnostics: this.skillDiagnostics }; }
	getPrompts(): { prompts: PromptTemplate[]; diagnostics: ResourceDiagnostic[] } { return { prompts: this.prompts, diagnostics: this.promptDiagnostics }; }
	getThemes(): { themes: Theme[]; diagnostics: ResourceDiagnostic[] } { return { themes: this.themes, diagnostics: this.themeDiagnostics }; }
	getAgentsFiles(): { agentsFiles: Array<{ path: string; content: string }> } { return { agentsFiles: this.agentsFiles }; }
	getSystemPrompt(): string | undefined { return this.systemPrompt; }
	getAppendSystemPrompt(): string[] { return this.appendSystemPrompt; }

	extendResources(paths: ResourceExtensionPaths): void {
		const skillPaths = normalizeExtensionPaths(paths.skillPaths ?? [], this.cwd);
		const promptPaths = normalizeExtensionPaths(paths.promptPaths ?? [], this.cwd);
		const themePaths = normalizeExtensionPaths(paths.themePaths ?? [], this.cwd);

		for (const entry of skillPaths) this.extensionSkillSourceInfos.set(entry.path, createSourceInfo(entry.path, entry.metadata));
		for (const entry of promptPaths) this.extensionPromptSourceInfos.set(entry.path, createSourceInfo(entry.path, entry.metadata));
		for (const entry of themePaths) this.extensionThemeSourceInfos.set(entry.path, createSourceInfo(entry.path, entry.metadata));

		if (skillPaths.length > 0) {
			this.lastSkillPaths = mergePaths(this.lastSkillPaths, skillPaths.map((e) => e.path), this.cwd);
			this.updateSkills(this.lastSkillPaths);
		}
		if (promptPaths.length > 0) {
			this.lastPromptPaths = mergePaths(this.lastPromptPaths, promptPaths.map((e) => e.path), this.cwd);
			this.updatePrompts(this.lastPromptPaths);
		}
		if (themePaths.length > 0) {
			this.lastThemePaths = mergePaths(this.lastThemePaths, themePaths.map((e) => e.path), this.cwd);
			this.updateThemes(this.lastThemePaths);
		}
	}

	async reload(): Promise<void> {
		await this.settingsManager.reload();
		const resolvedPaths = await this.packageManager.resolve();
		const cliExtensionPaths = await (this.packageManager as any).resolveExtensionSources(this.additionalExtensionPaths, { temporary: true });
		const metadataByPath = new Map<string, PathMetadata>();

		this.extensionSkillSourceInfos = new Map();
		this.extensionPromptSourceInfos = new Map();
		this.extensionThemeSourceInfos = new Map();

		const getEnabledResources = (resources: Array<{ path: string; enabled: boolean; metadata: PathMetadata }>) => {
			for (const r of resources) if (!metadataByPath.has(r.path)) metadataByPath.set(r.path, r.metadata);
			return resources.filter((r) => r.enabled);
		};

		const getEnabledPaths = (resources: Array<{ path: string; enabled: boolean; metadata: PathMetadata }>) =>
			getEnabledResources(resources).map((r) => r.path);

		const enabledExtensions = getEnabledPaths(resolvedPaths.extensions as any);
		const enabledSkillResources = getEnabledResources(resolvedPaths.skills as any);
		const enabledPrompts = getEnabledPaths(resolvedPaths.prompts as any);
		const enabledThemes = getEnabledPaths(resolvedPaths.themes as any);

		const mapSkillPath = (resource: { path: string; metadata: PathMetadata }): string => {
			if (resource.metadata.source !== "auto" && resource.metadata.origin !== "package") return resource.path;
			try {
				if (!statSync(resource.path).isDirectory()) return resource.path;
			} catch { return resource.path; }
			const skillFile = join(resource.path, "SKILL.md");
			if (existsSync(skillFile)) {
				if (!metadataByPath.has(skillFile)) metadataByPath.set(skillFile, resource.metadata);
				return skillFile;
			}
			return resource.path;
		};

		const enabledSkills = enabledSkillResources.map(mapSkillPath);

		for (const r of cliExtensionPaths.extensions) if (!metadataByPath.has(r.path)) metadataByPath.set(r.path, { source: "cli", scope: "temporary", origin: "top-level" });
		for (const r of cliExtensionPaths.skills) if (!metadataByPath.has(r.path)) metadataByPath.set(r.path, { source: "cli", scope: "temporary", origin: "top-level" });

		const cliEnabledExtensions = getEnabledPaths(cliExtensionPaths.extensions);
		const cliEnabledSkills = getEnabledPaths(cliExtensionPaths.skills);
		const cliEnabledPrompts = getEnabledPaths(cliExtensionPaths.prompts);
		const cliEnabledThemes = getEnabledPaths(cliExtensionPaths.themes);

		const extensionPaths = this.noExtensions ? cliEnabledExtensions : mergePaths(cliEnabledExtensions, enabledExtensions, this.cwd);
		const extensionsResult = await (loadExtensions as any)(extensionPaths, this.cwd, this.eventBus);
		const inlineExtensions = await loadExtensionFactories(this.extensionFactories, this.cwd, this.eventBus, extensionsResult.runtime);
		extensionsResult.extensions.push(...inlineExtensions.extensions);
		extensionsResult.errors.push(...inlineExtensions.errors);

		for (const conflict of detectExtensionConflicts(extensionsResult.extensions)) {
			extensionsResult.errors.push({ path: conflict.path, error: conflict.message });
		}

		for (const p of this.additionalExtensionPaths) {
			if (isLocalPath(p)) {
				const resolved = resolveResourcePath(p, this.cwd);
				if (!existsSync(resolved)) extensionsResult.errors.push({ path: resolved, error: `Extension path does not exist: ${resolved}` });
			}
		}
		this.extensionsResult = this.extensionsOverride ? this.extensionsOverride(extensionsResult) : extensionsResult;
		applyExtensionSourceInfo(this.extensionsResult.extensions, metadataByPath, this.agentDir, this.cwd);

		const skillPaths = this.noSkills
			? mergePaths(cliEnabledSkills, this.additionalSkillPaths, this.cwd)
			: mergePaths([...cliEnabledSkills, ...enabledSkills], this.additionalSkillPaths, this.cwd);
		this.lastSkillPaths = skillPaths;
		this.updateSkills(skillPaths, metadataByPath);
		for (const p of this.additionalSkillPaths) {
			if (isLocalPath(p)) {
				const resolved = resolveResourcePath(p, this.cwd);
				if (!existsSync(resolved) && !this.skillDiagnostics.some((d) => d.path === resolved)) {
					this.skillDiagnostics.push({ type: "error", message: "Skill path does not exist", path: resolved });
				}
			}
		}

		const promptPaths = this.noPromptTemplates
			? mergePaths(cliEnabledPrompts, this.additionalPromptTemplatePaths, this.cwd)
			: mergePaths([...cliEnabledPrompts, ...enabledPrompts], this.additionalPromptTemplatePaths, this.cwd);
		this.lastPromptPaths = promptPaths;
		this.updatePrompts(promptPaths, metadataByPath);
		for (const p of this.additionalPromptTemplatePaths) {
			if (isLocalPath(p)) {
				const resolved = resolveResourcePath(p, this.cwd);
				if (!existsSync(resolved) && !this.promptDiagnostics.some((d) => d.path === resolved)) {
					this.promptDiagnostics.push({ type: "error", message: "Prompt template path does not exist", path: resolved });
				}
			}
		}

		const themePaths = this.noThemes
			? mergePaths(cliEnabledThemes, this.additionalThemePaths, this.cwd)
			: mergePaths([...cliEnabledThemes, ...enabledThemes], this.additionalThemePaths, this.cwd);
		this.lastThemePaths = themePaths;
		this.updateThemes(themePaths, metadataByPath);
		for (const p of this.additionalThemePaths) {
			const resolved = resolveResourcePath(p, this.cwd);
			if (!existsSync(resolved) && !this.themeDiagnostics.some((d) => d.path === resolved)) {
				this.themeDiagnostics.push({ type: "error", message: "Theme path does not exist", path: resolved });
			}
		}

		const agentsFiles = { agentsFiles: this.noContextFiles ? [] : loadProjectContextFiles({ cwd: this.cwd, agentDir: this.agentDir }) };
		const resolvedAgentsFiles = this.agentsFilesOverride ? this.agentsFilesOverride(agentsFiles) : agentsFiles;
		this.agentsFiles = resolvedAgentsFiles.agentsFiles;

		const baseSystemPrompt = resolvePromptInput(this.systemPromptSource ?? discoverSystemPromptFile(this.cwd, this.agentDir), "system prompt");
		this.systemPrompt = this.systemPromptOverride ? this.systemPromptOverride(baseSystemPrompt) : baseSystemPrompt;

		const appendFile = discoverAppendSystemPromptFile(this.cwd, this.agentDir);
		const appendSources = this.appendSystemPromptSource ?? (appendFile ? [appendFile] : []);
		const baseAppend = appendSources.map((s) => resolvePromptInput(s, "append system prompt")).filter((s): s is string => s !== undefined);
		this.appendSystemPrompt = this.appendSystemPromptOverride ? this.appendSystemPromptOverride(baseAppend) : baseAppend;
	}

	private updateSkills(skillPaths: string[], metadataByPath?: Map<string, PathMetadata>): void {
		const res = updateSkillsFromPaths(this.cwd, this.agentDir, this.noSkills, skillPaths, this.extensionSkillSourceInfos, this.skillsOverride, metadataByPath);
		this.skills = res.skills;
		this.skillDiagnostics = res.diagnostics;
	}

	private updatePrompts(promptPaths: string[], metadataByPath?: Map<string, PathMetadata>): void {
		const res = updatePromptsFromPaths(this.cwd, this.agentDir, this.noPromptTemplates, promptPaths, this.extensionPromptSourceInfos, this.promptsOverride, metadataByPath);
		this.prompts = res.prompts;
		this.promptDiagnostics = res.diagnostics;
	}

	private updateThemes(themePaths: string[], metadataByPath?: Map<string, PathMetadata>): void {
		const res = updateThemesFromPaths(this.cwd, this.agentDir, this.noThemes, themePaths, this.extensionThemeSourceInfos, (p) => resolveResourcePath(p, this.cwd), this.themesOverride, metadataByPath);
		this.themes = res.themes;
		this.themeDiagnostics = res.diagnostics;
	}
}
