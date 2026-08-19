import { dirname, join, relative } from "node:path";
import { CONFIG_DIR_NAME } from "../app/app-entry/config.js";
import type { PackageSource, SettingsManager } from "../system-settings/settings-manager.js";
import type { ResourceItem } from "../interactive-ui/selectors-more/config-selector-data.js";

export function getTopLevelBaseDir(cwd: string, agentDir: string, scope: "user" | "project"): string {
	return scope === "project" ? join(cwd, CONFIG_DIR_NAME) : agentDir;
}

export function getResourcePattern(cwd: string, agentDir: string, item: ResourceItem): string {
	const scope = (item.metadata as any).scope as "user" | "project";
	const baseDir = (item.metadata as any).baseDir ?? getTopLevelBaseDir(cwd, agentDir, scope);
	return relative(baseDir, item.path);
}

export function getPackageResourcePattern(item: ResourceItem): string {
	const baseDir = (item.metadata as any).baseDir ?? dirname(item.path);
	return relative(baseDir, item.path);
}

export function toggleTopLevelResource(
	settingsManager: SettingsManager,
	cwd: string,
	agentDir: string,
	item: ResourceItem,
	enabled: boolean,
): void {
	const scope = (item.metadata as any).scope as "user" | "project";
	const settings = scope === "project" ? settingsManager.getProjectSettings() : settingsManager.getGlobalSettings();
	const arrayKey = item.resourceType as "extensions" | "skills" | "prompts" | "themes";
	const current = (settings[arrayKey] ?? []) as string[];
	const pattern = getResourcePattern(cwd, agentDir, item);
	const disablePattern = `-${pattern}`;
	const enablePattern = `+${pattern}`;

	const updated = current.filter((p) => {
		const stripped = p.startsWith("!") || p.startsWith("+") || p.startsWith("-") ? p.slice(1) : p;
		return stripped !== pattern;
	});

	if (enabled) updated.push(enablePattern);
	else updated.push(disablePattern);

	if (scope === "project") {
		if (arrayKey === "extensions") settingsManager.setProjectExtensionPaths(updated);
		else if (arrayKey === "skills") settingsManager.setProjectSkillPaths(updated);
		else if (arrayKey === "prompts") settingsManager.setProjectPromptTemplatePaths(updated);
		else if (arrayKey === "themes") settingsManager.setProjectThemePaths(updated);
	} else {
		if (arrayKey === "extensions") settingsManager.setExtensionPaths(updated);
		else if (arrayKey === "skills") settingsManager.setSkillPaths(updated);
		else if (arrayKey === "prompts") settingsManager.setPromptTemplatePaths(updated);
		else if (arrayKey === "themes") settingsManager.setThemePaths(updated);
	}
}

export function togglePackageResource(settingsManager: SettingsManager, item: ResourceItem, enabled: boolean): void {
	const scope = (item.metadata as any).scope as "user" | "project";
	const settings = scope === "project" ? settingsManager.getProjectSettings() : settingsManager.getGlobalSettings();
	const packages = [...(settings.packages ?? [])] as PackageSource[];
	const pkgIndex = packages.findIndex((pkg) => {
		const source = typeof pkg === "string" ? pkg : pkg.source;
		return source === (item.metadata as any).source;
	});

	if (pkgIndex === -1) return;

	let pkg = packages[pkgIndex];
	if (typeof pkg === "string") {
		pkg = { source: pkg };
		packages[pkgIndex] = pkg;
	}

	const arrayKey = item.resourceType as "extensions" | "skills" | "prompts" | "themes";
	const current = (pkg[arrayKey] ?? []) as string[];
	const pattern = getPackageResourcePattern(item);
	const disablePattern = `-${pattern}`;
	const enablePattern = `+${pattern}`;

	const updated = current.filter((p) => {
		const stripped = p.startsWith("!") || p.startsWith("+") || p.startsWith("-") ? p.slice(1) : p;
		return stripped !== pattern;
	});

	if (enabled) updated.push(enablePattern);
	else updated.push(disablePattern);

	(pkg as Record<string, unknown>)[arrayKey] = updated.length > 0 ? updated : undefined;

	const hasFilters = ["extensions", "skills", "prompts", "themes"].some(
		(k) => (pkg as Record<string, unknown>)[k] !== undefined,
	);
	if (!hasFilters) packages[pkgIndex] = (pkg as { source: string }).source;

	if (scope === "project") settingsManager.setProjectPackages(packages);
	else settingsManager.setPackages(packages);
}
