import { getAgentDir } from '../app/app-entry/config.js';
import {
	getBranchSummarySettings, getClearOnShrink, getCompactionSettings, getHttpIdleTimeoutMs,
	getImageWidthCells, getProviderRetrySettings, getRetrySettings, getSessionDir, getTreeFilterMode,
} from "./settings-manager-types.js";
import { migrateSettings } from "../system-core8/settings-manager-migration.js";
import { deepMergeSettings, FileSettingsStorage, InMemorySettingsStorage } from "./settings-manager-storage.js";
import type {
	PackageSource, Settings, SettingsError, SettingsScope,
	SettingsStorage, ThinkingBudgetsSettings, TransportSetting, WarningSettings,
} from "./settings-manager-types.js";

export * from "./settings-manager-types.js";
export * from "./settings-manager-storage.js";
export * from "../system-core8/settings-manager-migration.js";
export * from "./settings-manager-accessors.js";

export class SettingsManager {
	private storage: SettingsStorage;
	private globalSettings: Settings;
	private projectSettings: Settings;
	private settings: Settings;
	private modifiedFields = new Set<keyof Settings>();
	private modifiedNestedFields = new Map<keyof Settings, Set<string>>();
	private modifiedProjectFields = new Set<keyof Settings>();
	private modifiedProjectNestedFields = new Map<keyof Settings, Set<string>>();
	private globalSettingsLoadError: Error | null = null;
	private projectSettingsLoadError: Error | null = null;
	private writeQueue: Promise<void> = Promise.resolve();
	private errors: SettingsError[];

	private constructor(storage: SettingsStorage, initialGlobal: Settings, initialProject: Settings, globalLoadError: Error | null = null, projectLoadError: Error | null = null, initialErrors: SettingsError[] = []) {
		this.storage = storage;
		this.globalSettings = initialGlobal;
		this.projectSettings = initialProject;
		this.globalSettingsLoadError = globalLoadError;
		this.projectSettingsLoadError = projectLoadError;
		this.errors = [...initialErrors];
		this.settings = deepMergeSettings(this.globalSettings, this.projectSettings);
	}

	static create(cwd: string, agentDir: string = getAgentDir()): SettingsManager {
		return SettingsManager.fromStorage(new FileSettingsStorage(cwd, agentDir));
	}

	static fromStorage(storage: SettingsStorage): SettingsManager {
		const globalLoad = SettingsManager.tryLoadFromStorage(storage, "global");
		const projectLoad = SettingsManager.tryLoadFromStorage(storage, "project");
		const initialErrors: SettingsError[] = [];
		if (globalLoad.error) initialErrors.push({ scope: "global", error: globalLoad.error });
		if (projectLoad.error) initialErrors.push({ scope: "project", error: projectLoad.error });
		return new SettingsManager(storage, globalLoad.settings, projectLoad.settings, globalLoad.error, projectLoad.error, initialErrors);
	}

	static inMemory(settings: Partial<Settings> = {}): SettingsManager {
		const storage = new InMemorySettingsStorage();
		const initialSettings = migrateSettings(structuredClone(settings) as Record<string, unknown>);
		storage.withLock("global", () => JSON.stringify(initialSettings, null, 2));
		return SettingsManager.fromStorage(storage);
	}

	private static loadFromStorage(storage: SettingsStorage, scope: SettingsScope): Settings {
		let content: string | undefined;
		storage.withLock(scope, (current) => { content = current; return undefined; });
		return content ? migrateSettings(JSON.parse(content)) : {};
	}

	private static tryLoadFromStorage(storage: SettingsStorage, scope: SettingsScope): { settings: Settings; error: Error | null } {
		try { return { settings: SettingsManager.loadFromStorage(storage, scope), error: null }; }
		catch (error) { return { settings: {}, error: error as Error }; }
	}

	getGlobalSettings(): Settings { return structuredClone(this.globalSettings); }
	getProjectSettings(): Settings { return structuredClone(this.projectSettings); }

	async reload(): Promise<void> {
		await this.writeQueue;
		const globalLoad = SettingsManager.tryLoadFromStorage(this.storage, "global");
		if (!globalLoad.error) { this.globalSettings = globalLoad.settings; this.globalSettingsLoadError = null; }
		else { this.globalSettingsLoadError = globalLoad.error; this.recordError("global", globalLoad.error); }
		this.modifiedFields.clear(); this.modifiedNestedFields.clear(); this.modifiedProjectFields.clear(); this.modifiedProjectNestedFields.clear();

		const projectLoad = SettingsManager.tryLoadFromStorage(this.storage, "project");
		if (!projectLoad.error) { this.projectSettings = projectLoad.settings; this.projectSettingsLoadError = null; }
		else { this.projectSettingsLoadError = projectLoad.error; this.recordError("project", projectLoad.error); }
		this.settings = deepMergeSettings(this.globalSettings, this.projectSettings);
	}

	applyOverrides(overrides: Partial<Settings>): void { this.settings = deepMergeSettings(this.settings, overrides); }

	private markModified(field: keyof Settings, nestedKey?: string): void {
		this.modifiedFields.add(field);
		if (nestedKey) {
			if (!this.modifiedNestedFields.has(field)) this.modifiedNestedFields.set(field, new Set());
			this.modifiedNestedFields.get(field)!.add(nestedKey);
		}
	}

	private markProjectModified(field: keyof Settings, nestedKey?: string): void {
		this.modifiedProjectFields.add(field);
		if (nestedKey) {
			if (!this.modifiedProjectNestedFields.has(field)) this.modifiedProjectNestedFields.set(field, new Set());
			this.modifiedProjectNestedFields.get(field)!.add(nestedKey);
		}
	}

	private recordError(scope: SettingsScope, error: unknown): void {
		this.errors.push({ scope, error: error instanceof Error ? error : new Error(String(error)) });
	}

	private clearModifiedScope(scope: SettingsScope): void {
		if (scope === "global") { this.modifiedFields.clear(); this.modifiedNestedFields.clear(); return; }
		this.modifiedProjectFields.clear(); this.modifiedProjectNestedFields.clear();
	}

	private enqueueWrite(scope: SettingsScope, task: () => void): void {
		this.writeQueue = this.writeQueue.then(() => { task(); this.clearModifiedScope(scope); }).catch((error) => { this.recordError(scope, error); });
	}

	private cloneModifiedNestedFields(source: Map<keyof Settings, Set<string>>): Map<keyof Settings, Set<string>> {
		const snapshot = new Map<keyof Settings, Set<string>>();
		for (const [key, value] of source.entries()) snapshot.set(key, new Set(value));
		return snapshot;
	}

	private persistScopedSettings(scope: SettingsScope, snapshotSettings: Settings, modifiedFields: Set<keyof Settings>, modifiedNestedFields: Map<keyof Settings, Set<string>>): void {
		this.storage.withLock(scope, (current) => {
			const currentFileSettings = current ? migrateSettings(JSON.parse(current) as Record<string, unknown>) : {};
			const mergedSettings: Settings = { ...currentFileSettings };
			for (const field of modifiedFields) {
				const value = snapshotSettings[field];
				if (modifiedNestedFields.has(field) && typeof value === "object" && value !== null) {
					const nestedModified = modifiedNestedFields.get(field)!;
					const baseNested = (currentFileSettings[field] as Record<string, unknown>) ?? {};
					const inMemoryNested = value as Record<string, unknown>;
					const mergedNested = { ...baseNested };
					for (const nestedKey of nestedModified) mergedNested[nestedKey] = inMemoryNested[nestedKey];
					(mergedSettings as Record<string, unknown>)[field] = mergedNested;
				} else {
					(mergedSettings as Record<string, unknown>)[field] = value;
				}
			}
			return JSON.stringify(mergedSettings, null, 2);
		});
	}

	private save(): void {
		this.settings = deepMergeSettings(this.globalSettings, this.projectSettings);
		if (this.globalSettingsLoadError) return;
		const snapshotGlobalSettings = structuredClone(this.globalSettings);
		const modifiedFields = new Set(this.modifiedFields);
		const modifiedNestedFields = this.cloneModifiedNestedFields(this.modifiedNestedFields);
		this.enqueueWrite("global", () => { this.persistScopedSettings("global", snapshotGlobalSettings, modifiedFields, modifiedNestedFields); });
	}

	private saveProjectSettings(settings: Settings): void {
		this.projectSettings = structuredClone(settings);
		this.settings = deepMergeSettings(this.globalSettings, this.projectSettings);
		if (this.projectSettingsLoadError) return;
		const snapshotProjectSettings = structuredClone(this.projectSettings);
		const modifiedFields = new Set(this.modifiedProjectFields);
		const modifiedNestedFields = this.cloneModifiedNestedFields(this.modifiedProjectNestedFields);
		this.enqueueWrite("project", () => { this.persistScopedSettings("project", snapshotProjectSettings, modifiedFields, modifiedNestedFields); });
	}

	async flush(): Promise<void> { await this.writeQueue; }
	drainErrors(): SettingsError[] { const drained = [...this.errors]; this.errors = []; return drained; }

	getLastChangelogVersion(): string | undefined { return this.settings.lastChangelogVersion; }
	setLastChangelogVersion(version: string): void { this.globalSettings.lastChangelogVersion = version; this.markModified("lastChangelogVersion"); this.save(); }
	getSessionDir(): string | undefined { return getSessionDir(this.settings); }

	getDefaultProvider(): string | undefined { return this.settings.defaultProvider; }
	getDefaultModel(): string | undefined { return this.settings.defaultModel; }
	setDefaultProvider(provider: string): void { this.globalSettings.defaultProvider = provider; this.markModified("defaultProvider"); this.save(); }
	setDefaultModel(modelId: string): void { this.globalSettings.defaultModel = modelId; this.markModified("defaultModel"); this.save(); }
	setDefaultModelAndProvider(provider: string, modelId: string): void { this.globalSettings.defaultProvider = provider; this.globalSettings.defaultModel = modelId; this.markModified("defaultProvider"); this.markModified("defaultModel"); this.save(); }

	getSteeringMode(): "all" | "one-at-a-time" { return this.settings.steeringMode || "one-at-a-time"; }
	setSteeringMode(mode: "all" | "one-at-a-time"): void { this.globalSettings.steeringMode = mode; this.markModified("steeringMode"); this.save(); }
	getFollowUpMode(): "all" | "one-at-a-time" { return this.settings.followUpMode || "one-at-a-time"; }
	setFollowUpMode(mode: "all" | "one-at-a-time"): void { this.globalSettings.followUpMode = mode; this.markModified("followUpMode"); this.save(); }

	getTheme(): string | undefined { return this.settings.theme; }
	setTheme(theme: string): void { this.globalSettings.theme = theme; this.markModified("theme"); this.save(); }
	getDefaultThinkingLevel(): "off" | "minimal" | "low" | "medium" | "high" | "xhigh" | undefined { return this.settings.defaultThinkingLevel; }
	setDefaultThinkingLevel(level: "off" | "minimal" | "low" | "medium" | "high" | "xhigh"): void { this.globalSettings.defaultThinkingLevel = level; this.markModified("defaultThinkingLevel"); this.save(); }
	getTransport(): TransportSetting { return this.settings.transport ?? "auto"; }
	setTransport(transport: TransportSetting): void { this.globalSettings.transport = transport; this.markModified("transport"); this.save(); }

	getCompactionEnabled(): boolean { return this.settings.compaction?.enabled ?? true; }
	setCompactionEnabled(enabled: boolean): void { if (!this.globalSettings.compaction) this.globalSettings.compaction = {}; this.globalSettings.compaction.enabled = enabled; this.markModified("compaction", "enabled"); this.save(); }
	getCompactionReserveTokens(): number { return this.settings.compaction?.reserveTokens ?? 16384; }
	getCompactionKeepRecentTokens(): number { return this.settings.compaction?.keepRecentTokens ?? 20000; }
	getCompactionSettings(): { enabled: boolean; reserveTokens: number; keepRecentTokens: number } { return getCompactionSettings(this.settings); }

	getBranchSummarySettings(): { reserveTokens: number; skipPrompt: boolean } { return getBranchSummarySettings(this.settings); }
	getBranchSummarySkipPrompt(): boolean { return this.settings.branchSummary?.skipPrompt ?? false; }
	getRetryEnabled(): boolean { return this.settings.retry?.enabled ?? true; }
	setRetryEnabled(enabled: boolean): void { if (!this.globalSettings.retry) this.globalSettings.retry = {}; this.globalSettings.retry.enabled = enabled; this.markModified("retry", "enabled"); this.save(); }
	getRetrySettings(): { enabled: boolean; maxRetries: number; baseDelayMs: number } { return getRetrySettings(this.settings); }

	getHttpIdleTimeoutMs(): number { return getHttpIdleTimeoutMs(this.settings); }
	setHttpIdleTimeoutMs(timeoutMs: number): void {
		if (!Number.isFinite(timeoutMs) || timeoutMs < 0) throw new Error(`Invalid httpIdleTimeoutMs setting: ${String(timeoutMs)}`);
		this.globalSettings.httpIdleTimeoutMs = Math.floor(timeoutMs); this.markModified("httpIdleTimeoutMs"); this.save();
	}
	getProviderRetrySettings(): { timeoutMs?: number; maxRetries?: number; maxRetryDelayMs: number } { return getProviderRetrySettings(this.settings); }

	getHideThinkingBlock(): boolean { return this.settings.hideThinkingBlock ?? false; }
	setHideThinkingBlock(hide: boolean): void { this.globalSettings.hideThinkingBlock = hide; this.markModified("hideThinkingBlock"); this.save(); }
	getShellPath(): string | undefined { return this.settings.shellPath; }
	setShellPath(path: string | undefined): void { this.globalSettings.shellPath = path; this.markModified("shellPath"); this.save(); }
	getQuietStartup(): boolean { return this.settings.quietStartup ?? false; }
	setQuietStartup(quiet: boolean): void { this.globalSettings.quietStartup = quiet; this.markModified("quietStartup"); this.save(); }
	getShellCommandPrefix(): string | undefined { return this.settings.shellCommandPrefix; }
	setShellCommandPrefix(prefix: string | undefined): void { this.globalSettings.shellCommandPrefix = prefix; this.markModified("shellCommandPrefix"); this.save(); }
	getNpmCommand(): string[] | undefined { return this.settings.npmCommand ? [...this.settings.npmCommand] : undefined; }
	setNpmCommand(command: string[] | undefined): void { this.globalSettings.npmCommand = command ? [...command] : undefined; this.markModified("npmCommand"); this.save(); }
	getCollapseChangelog(): boolean { return this.settings.collapseChangelog ?? false; }
	setCollapseChangelog(collapse: boolean): void { this.globalSettings.collapseChangelog = collapse; this.markModified("collapseChangelog"); this.save(); }
	getEnableInstallTelemetry(): boolean { return this.settings.enableInstallTelemetry ?? true; }
	setEnableInstallTelemetry(enabled: boolean): void { this.globalSettings.enableInstallTelemetry = enabled; this.markModified("enableInstallTelemetry"); this.save(); }

	getPackages(): PackageSource[] { return [...(this.settings.packages ?? [])]; }
	setPackages(packages: PackageSource[]): void { this.globalSettings.packages = packages; this.markModified("packages"); this.save(); }
	setProjectPackages(packages: PackageSource[]): void { const ps = structuredClone(this.projectSettings); ps.packages = packages; this.markProjectModified("packages"); this.saveProjectSettings(ps); }

	getExtensionPaths(): string[] { return [...(this.settings.extensions ?? [])]; }
	setExtensionPaths(paths: string[]): void { this.globalSettings.extensions = paths; this.markModified("extensions"); this.save(); }
	setProjectExtensionPaths(paths: string[]): void { const ps = structuredClone(this.projectSettings); ps.extensions = paths; this.markProjectModified("extensions"); this.saveProjectSettings(ps); }

	getSkillPaths(): string[] { return [...(this.settings.skills ?? [])]; }
	setSkillPaths(paths: string[]): void { this.globalSettings.skills = paths; this.markModified("skills"); this.save(); }
	setProjectSkillPaths(paths: string[]): void { const ps = structuredClone(this.projectSettings); ps.skills = paths; this.markProjectModified("skills"); this.saveProjectSettings(ps); }

	getPromptTemplatePaths(): string[] { return [...(this.settings.prompts ?? [])]; }
	setPromptTemplatePaths(paths: string[]): void { this.globalSettings.prompts = paths; this.markModified("prompts"); this.save(); }
	setProjectPromptTemplatePaths(paths: string[]): void { const ps = structuredClone(this.projectSettings); ps.prompts = paths; this.markProjectModified("prompts"); this.saveProjectSettings(ps); }

	getThemePaths(): string[] { return [...(this.settings.themes ?? [])]; }
	setThemePaths(paths: string[]): void { this.globalSettings.themes = paths; this.markModified("themes"); this.save(); }
	setProjectThemePaths(paths: string[]): void { const ps = structuredClone(this.projectSettings); ps.themes = paths; this.markProjectModified("themes"); this.saveProjectSettings(ps); }

	getEnableSkillCommands(): boolean { return this.settings.enableSkillCommands ?? true; }
	setEnableSkillCommands(enabled: boolean): void { this.globalSettings.enableSkillCommands = enabled; this.markModified("enableSkillCommands"); this.save(); }

	getThinkingBudgets(): ThinkingBudgetsSettings | undefined { return this.settings.thinkingBudgets; }
	getShowImages(): boolean { return this.settings.terminal?.showImages ?? true; }
	setShowImages(show: boolean): void { if (!this.globalSettings.terminal) this.globalSettings.terminal = {}; this.globalSettings.terminal.showImages = show; this.markModified("terminal", "showImages"); this.save(); }
	getImageWidthCells(): number { return getImageWidthCells(this.settings); }
	setImageWidthCells(width: number): void { if (!this.globalSettings.terminal) this.globalSettings.terminal = {}; this.globalSettings.terminal.imageWidthCells = Math.max(1, Math.floor(width)); this.markModified("terminal", "imageWidthCells"); this.save(); }

	getClearOnShrink(): boolean { return getClearOnShrink(this.settings); }
	setClearOnShrink(enabled: boolean): void { if (!this.globalSettings.terminal) this.globalSettings.terminal = {}; this.globalSettings.terminal.clearOnShrink = enabled; this.markModified("terminal", "clearOnShrink"); this.save(); }
	getShowTerminalProgress(): boolean { return this.settings.terminal?.showTerminalProgress ?? false; }
	setShowTerminalProgress(enabled: boolean): void { if (!this.globalSettings.terminal) this.globalSettings.terminal = {}; this.globalSettings.terminal.showTerminalProgress = enabled; this.markModified("terminal", "showTerminalProgress"); this.save(); }

	getImageAutoResize(): boolean { return this.settings.images?.autoResize ?? true; }
	setImageAutoResize(enabled: boolean): void { if (!this.globalSettings.images) this.globalSettings.images = {}; this.globalSettings.images.autoResize = enabled; this.markModified("images", "autoResize"); this.save(); }
	getBlockImages(): boolean { return this.settings.images?.blockImages ?? false; }
	setBlockImages(blocked: boolean): void { if (!this.globalSettings.images) this.globalSettings.images = {}; this.globalSettings.images.blockImages = blocked; this.markModified("images", "blockImages"); this.save(); }

	getEnabledModels(): string[] | undefined { return this.settings.enabledModels; }
	setEnabledModels(patterns: string[] | undefined): void { this.globalSettings.enabledModels = patterns; this.markModified("enabledModels"); this.save(); }
	getDoubleEscapeAction(): "fork" | "tree" | "none" { return this.settings.doubleEscapeAction ?? "tree"; }
	setDoubleEscapeAction(action: "fork" | "tree" | "none"): void { this.globalSettings.doubleEscapeAction = action; this.markModified("doubleEscapeAction"); this.save(); }
	getTreeFilterMode(): "default" | "no-tools" | "user-only" | "labeled-only" | "all" { return getTreeFilterMode(this.settings) as any; }
	setTreeFilterMode(mode: "default" | "no-tools" | "user-only" | "labeled-only" | "all"): void { this.globalSettings.treeFilterMode = mode; this.markModified("treeFilterMode"); this.save(); }

	getShowHardwareCursor(): boolean { return this.settings.showHardwareCursor ?? process.env.PI_HARDWARE_CURSOR === "1"; }
	setShowHardwareCursor(enabled: boolean): void { this.globalSettings.showHardwareCursor = enabled; this.markModified("showHardwareCursor"); this.save(); }
	getEditorPaddingX(): number { return this.settings.editorPaddingX ?? 0; }
	setEditorPaddingX(padding: number): void { this.globalSettings.editorPaddingX = Math.max(0, Math.min(3, Math.floor(padding))); this.markModified("editorPaddingX"); this.save(); }
	getAutocompleteMaxVisible(): number { return this.settings.autocompleteMaxVisible ?? 5; }
	setAutocompleteMaxVisible(maxVisible: number): void { this.globalSettings.autocompleteMaxVisible = Math.max(3, Math.min(20, Math.floor(maxVisible))); this.markModified("autocompleteMaxVisible"); this.save(); }
	getCodeBlockIndent(): string { return this.settings.markdown?.codeBlockIndent ?? "  "; }
	getWarnings(): WarningSettings { return { ...(this.settings.warnings ?? {}) }; }
	setWarnings(warnings: WarningSettings): void { this.globalSettings.warnings = { ...warnings }; this.markModified("warnings"); this.save(); }
}
