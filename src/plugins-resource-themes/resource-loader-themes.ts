import { existsSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { CONFIG_DIR_NAME } from "../app/app-entry/config.js";
import { loadThemeFromPath, type Theme } from "../interactive-theme-color/theme.js";
import type { ResourceDiagnostic } from "../../packages/ai/src/utils-helpers/diagnostics.js";

export function loadThemeFromFile(filePath: string, themes: Theme[], diagnostics: ResourceDiagnostic[]): void {
	{
		themes.push(loadThemeFromPath(filePath));
	}
}

export function loadThemesFromDir(dir: string, themes: Theme[], diagnostics: ResourceDiagnostic[]): void {
	if (!existsSync(dir)) return;
	{
		const entries = readdirSync(dir, { withFileTypes: true });
		for (const entry of entries) {
			let isFile = entry.isFile();
			if (entry.isSymbolicLink()) {
				{
					isFile = statSync(join(dir, entry.name)).isFile();
				}
			}
			if (!isFile || !entry.name.endsWith(".json")) continue;
			loadThemeFromFile(join(dir, entry.name), themes, diagnostics);
		}
	}
}

export function loadThemes(
	agentDir: string,
	cwd: string,
	resolveResourcePath: (p: string) => string,
	paths: string[],
	includeDefaults: boolean = true,
): { themes: Theme[]; diagnostics: ResourceDiagnostic[] } {
	const themes: Theme[] = [];
	const diagnostics: ResourceDiagnostic[] = [];
	if (includeDefaults) {
		const defaultDirs = [join(agentDir, "themes"), join(cwd, CONFIG_DIR_NAME, "themes")];
		for (const dir of defaultDirs) loadThemesFromDir(dir, themes, diagnostics);
	}

	for (const p of paths) {
		const resolved = resolveResourcePath(p);
		if (!existsSync(resolved)) {
			diagnostics.push({ type: "warning", message: "theme path does not exist", path: resolved });
			continue;
		}

		{
			const stats = statSync(resolved);
			if (stats.isDirectory()) {
				loadThemesFromDir(resolved, themes, diagnostics);
			} else if (stats.isFile() && resolved.endsWith(".json")) {
				loadThemeFromFile(resolved, themes, diagnostics);
			} else {
				diagnostics.push({ type: "warning", message: "theme path is not a json file", path: resolved });
			}
		}
	}

	return { themes, diagnostics };
}

export function dedupeThemes(themes: Theme[]): { themes: Theme[]; diagnostics: ResourceDiagnostic[] } {
	const seen = new Map<string, Theme>();
	const diagnostics: ResourceDiagnostic[] = [];

	for (const t of themes) {
		const name = t.name ?? "unnamed";
		const existing = seen.get(name);
		if (existing) {
			diagnostics.push({
				type: "warning" as any,
				message: `name "${name}" collision`,
				path: t.sourcePath,
				collision: {
					resourceType: "theme",
					name,
					winnerPath: existing.sourcePath ?? "<builtin>",
					loserPath: t.sourcePath ?? "<builtin>",
				},
			});
		} else {
			seen.set(name, t);
		}
	}

	return { themes: Array.from(seen.values()), diagnostics };
}
